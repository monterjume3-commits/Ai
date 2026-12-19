use crate::models::{RobloxGameInfo, RobloxPlayerInfo};
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;

pub fn is_web_image_url(url: &str) -> bool {
    let u = url.trim();
    u.starts_with("https://") || u.starts_with("http://")
}

pub async fn resolve_roblox_avatar_url(state: &AppState, user_id: i64) -> Option<String> {
    if user_id <= 0 {
        return None;
    }
    if let Some(cached) = state
        .avatar_cache
        .lock()
        .expect("avatar cache lock")
        .get(&user_id)
        .cloned()
    {
        return Some(cached);
    }

    let endpoint = format!(
        "https://thumbnails.roblox.com/v1/users/avatar-headshot?userIds={user_id}&size=150x150&format=Png&isCircular=false"
    );
    let resp = state
        .http
        .get(&endpoint)
        .timeout(Duration::from_secs(4))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body: Value = resp.json().await.ok()?;
    let image_url = body["data"]
        .as_array()?
        .first()?
        .get("imageUrl")?
        .as_str()?
        .trim()
        .to_string();
    if !image_url.starts_with("https://") {
        return None;
    }
    state
        .avatar_cache
        .lock()
        .expect("avatar cache lock")
        .insert(user_id, image_url.clone());
    Some(image_url)
}

#[derive(Deserialize)]
pub struct LoaderQuery {
    pub token: Option<String>,
}

#[derive(Deserialize)]
pub struct AgentPayload {
    pub action: String,
    pub token: String,
    pub player: Option<RobloxPlayerInfo>,
    pub game: Option<RobloxGameInfo>,
    pub executor: Option<String>,
    #[serde(rename = "commandId")]
    pub command_id: Option<String>,
    pub data: Option<Value>,
    pub ok: Option<bool>,
    pub output: Option<String>,
    pub error: Option<String>,
}

pub fn render_loader_script(api_base: &str, token: &str) -> String {
    let api_url = format!("{}/api/roblox/agent", api_base.trim_end_matches('/'));
    format!(
        r#"--[[
  Ryzex DEX AI — Roblox DEX Connector
  วิธีใช้: รันสคริปต์นี้ใน Roblox Executor ขณะอยู่ในเกมที่ต้องการ
  หนึ่งสคริปต์ = หนึ่งแชท = หนึ่งการเชื่อมต่อ
  ห้ามแก้ไข TOKEN เพราะใช้ผูกกับแชทของคุณ
]]

local API_URL = "{api_url}"
local TOKEN = "{token}"

local Players = game:GetService("Players")
local HttpService = game:GetService("HttpService")
local lp = Players.LocalPlayer

local requestFn = (syn and syn.request)
  or (http and http.request)
  or http_request
  or (fluxus and fluxus.request)
  or request

if type(requestFn) ~= "function" then
  warn("[RyzexDEX] Executor นี้ไม่รองรับ HTTP request — ไม่สามารถเชื่อมต่อได้")
  return
end

local waitFn = (task and task.wait) or wait

-- Single-instance guard: re-running this connector cleanly stops any previous loop for the same chat token
local __env = (type(getgenv) == "function" and getgenv()) or _G
local __connKey = "__RYZEX_DEX_AI_CONN_" .. TOKEN
local __runNonce = tostring(os.clock()) .. "_" .. tostring(math.random(100000, 999999))
__env[__connKey] = __runNonce
local function isActiveConn()
  return __env[__connKey] == __runNonce
end

local function httpPost(payload)
  local ok, res = pcall(function()
    return requestFn({{
      Url = API_URL,
      Method = "POST",
      Headers = {{
        ["Content-Type"] = "application/json",
        ["Accept"] = "application/json",
      }},
      Body = HttpService:JSONEncode(payload),
    }})
  end)
  if not ok or type(res) ~= "table" then
    return nil, "network_error", nil
  end
  local status = tonumber(res.StatusCode or res.status or 0) or 0
  local body = res.Body or res.body or ""
  local decoded = nil
  if type(body) == "string" and #body > 0 then
    pcall(function()
      decoded = HttpService:JSONDecode(body)
    end)
  end
  if status >= 400 then
    local message = decoded and (decoded.error or decoded.message) or ("http_" .. tostring(status))
    if type(message) == "table" then
      message = message.message or message.code or ("http_" .. tostring(status))
    end
    return nil, tostring(message), status
  end
  if type(decoded) ~= "table" then
    return nil, "invalid_json", status
  end
  return decoded, nil, status
end

local function api(action, extra)
  local payload = extra or {{}}
  payload.action = action
  payload.token = TOKEN
  return httpPost(payload)
end

local function safeGet(obj, key, default)
  local ok, value = pcall(function()
    return obj[key]
  end)
  if ok and value ~= nil then
    return value
  end
  return default
end

local function round2(n)
  return math.floor(n * 100 + 0.5) / 100
end

local function vec3(value)
  if typeof(value) == "Vector3" then
    return {{ x = round2(value.X), y = round2(value.Y), z = round2(value.Z) }}
  end
  return nil
end

local function readProps(inst)
  local props = {{}}
  local name = safeGet(inst, "Name", nil)
  if type(name) == "string" then props.Name = name end
  local className = safeGet(inst, "ClassName", nil)
  if type(className) == "string" then props.ClassName = className end
  local parent = safeGet(inst, "Parent", nil)
  if parent then
    local parentName = safeGet(parent, "Name", nil)
    if type(parentName) == "string" then props.Parent = parentName end
  end
  local position = vec3(safeGet(inst, "Position", nil))
  if position then props.Position = position end
  local size = vec3(safeGet(inst, "Size", nil))
  if size then props.Size = size end
  local cf = safeGet(inst, "CFrame", nil)
  if typeof(cf) == "CFrame" then
    local p = cf.Position
    props.CFrame = string.format("(%.2f, %.2f, %.2f)", p.X, p.Y, p.Z)
  end
  local transparency = safeGet(inst, "Transparency", nil)
  if type(transparency) == "number" then props.Transparency = round2(transparency) end
  local anchored = safeGet(inst, "Anchored", nil)
  if type(anchored) == "boolean" then props.Anchored = anchored end
  local canCollide = safeGet(inst, "CanCollide", nil)
  if type(canCollide) == "boolean" then props.CanCollide = canCollide end
  local color = safeGet(inst, "Color", nil)
  if typeof(color) == "Color3" then
    props.Color = {{
      r = math.floor(color.R * 255 + 0.5),
      g = math.floor(color.G * 255 + 0.5),
      b = math.floor(color.B * 255 + 0.5),
    }}
  end
  local material = safeGet(inst, "Material", nil)
  if material ~= nil then props.Material = tostring(material) end
  return props
end

local SERVICES = {{
  "Workspace",
  "Players",
  "Lighting",
  "ReplicatedStorage",
  "ServerStorage",
  "StarterGui",
  "StarterPack",
  "StarterPlayer",
  "SoundService",
}}

local function buildNode(inst, path, depth, maxDepth, maxNodes, state)
  if state.nodes >= maxNodes then
    state.truncated = true
    return nil
  end
  state.nodes += 1
  if state.nodes % 250 == 0 then
    waitFn()
  end
  local node = {{
    name = tostring(safeGet(inst, "Name", "Instance")),
    className = tostring(safeGet(inst, "ClassName", "Instance")),
    path = path,
    depth = depth,
    accessible = true,
    childCount = 0,
    properties = readProps(inst),
  }}
  local okKids, kids = pcall(function()
    return inst:GetChildren()
  end)
  if not okKids or type(kids) ~= "table" then
    node.accessible = false
    node.error = "no_access"
    return node
  end
  node.childCount = #kids
  if #kids > 0 and depth < maxDepth then
    local children = {{}}
    for _, child in ipairs(kids) do
      if state.nodes >= maxNodes then
        state.truncated = true
        node.truncated = true
        break
      end
      local childName = tostring(safeGet(child, "Name", "Instance"))
      local childNode = buildNode(child, path .. "." .. childName, depth + 1, maxDepth, maxNodes, state)
      if childNode then
        table.insert(children, childNode)
      end
    end
    node.children = children
  elseif #kids > 0 and depth >= maxDepth then
    node.truncated = true
  end
  return node
end

local function collectSnapshot(maxDepth, maxNodes)
  maxDepth = math.max(1, math.min(tonumber(maxDepth) or 4, 8))
  maxNodes = math.max(50, math.min(tonumber(maxNodes) or 1200, 2500))
  local snapshot = {{
    capturedAt = os.time(),
    services = {{}},
    stats = {{ totalNodes = 0, accessibleServices = 0, inaccessibleServices = 0, truncated = false }},
  }}
  local state = {{ nodes = 0, truncated = false }}
  for _, serviceName in ipairs(SERVICES) do
    local servicePath = "game." .. serviceName
    local service = {{ name = serviceName, path = servicePath, accessible = false, children = {{}} }}
    local ok, svc = pcall(function()
      return game:GetService(serviceName)
    end)
    if ok and svc then
      local okKids, kids = pcall(function()
        return svc:GetChildren()
      end)
      if okKids and type(kids) == "table" then
        service.accessible = true
        snapshot.stats.accessibleServices += 1
        for _, child in ipairs(kids) do
          if state.nodes >= maxNodes then
            state.truncated = true
            break
          end
          local childName = tostring(safeGet(child, "Name", "Instance"))
          local node = buildNode(child, servicePath .. "." .. childName, 1, maxDepth, maxNodes, state)
          if node then table.insert(service.children, node) end
        end
      else
        service.accessible = false
        service.error = "no_access"
        snapshot.stats.inaccessibleServices += 1
      end
    else
      service.accessible = false
      service.error = "service_unavailable"
      snapshot.stats.inaccessibleServices += 1
    end
    if state.nodes >= maxNodes then
      service.truncated = true
      state.truncated = true
    end
    table.insert(snapshot.services, service)
  end
  snapshot.stats.totalNodes = state.nodes
  snapshot.stats.truncated = state.truncated
  return snapshot
end

local function handleCommand(cmd)
  if type(cmd) ~= "table" or type(cmd.id) ~= "string" then return end
  if cmd.type == "scan" then
    local payload = type(cmd.payload) == "table" and cmd.payload or {{}}
    local snapshot = collectSnapshot(payload.maxDepth, payload.maxNodes)
    api("snapshot", {{ commandId = cmd.id, data = snapshot }})
  elseif cmd.type == "execute" then
    local payload = type(cmd.payload) == "table" and cmd.payload or {{}}
    local code = payload.code
    local filename = tostring(payload.filename or "generated_script.lua")
    if type(code) ~= "string" or #code == 0 then
      api("result", {{ commandId = cmd.id, ok = false, error = "empty_code" }})
      return
    end
    if type(loadstring) ~= "function" then
      api("result", {{ commandId = cmd.id, ok = false, error = "loadstring_not_supported" }})
      return
    end
    local fn, loadErr = loadstring(code, "@" .. filename)
    if not fn then
      api("result", {{ commandId = cmd.id, ok = false, error = tostring(loadErr or "syntax_error") }})
      return
    end
    local function packResults(...)
      return {{ n = select('#', ...), ... }}
    end
    local results = packResults(pcall(fn))
    if results[1] then
      local parts = {{}}
      for index = 2, results.n do
        parts[#parts + 1] = tostring(results[index])
      end
      api("result", {{ commandId = cmd.id, ok = true, output = table.concat(parts, " ") }})
    else
      api("result", {{ commandId = cmd.id, ok = false, error = tostring(results[2] or "runtime_error") }})
    end
  elseif cmd.type == "ping" then
    api("result", {{ commandId = cmd.id, ok = true, output = "pong" }})
  end
end

-- Run commands in separate scheduler tasks. Large scans and script execution
-- must never block the connection loop (poll + heartbeat).
local activeCommands = {{}}
local function dispatchCommand(cmd)
  if type(cmd) ~= "table" or type(cmd.id) ~= "string" then return end
  if activeCommands[cmd.id] then return end
  activeCommands[cmd.id] = true
  task.spawn(function()
    local ok, err = pcall(handleCommand, cmd)
    activeCommands[cmd.id] = nil
    if not ok then
      warn("[RyzexDEX] คำสั่งทำงานผิดพลาด: " .. tostring(err))
    end
  end)
end

local gameInfo = {{
  gameId = tostring(game.GameId),
  placeId = tostring(game.PlaceId),
  name = tostring(game.Name),
  creator = "",
}}
pcall(function()
  local product = game:GetService("MarketplaceService"):GetProductInfo(game.PlaceId)
  if type(product) == "table" and product.Creator then
    gameInfo.creator = tostring(product.Creator.Name or "")
  end
end)

local avatarUrl = ""
pcall(function()
  avatarUrl = Players:GetUserThumbnailAsync(lp.UserId, Enum.ThumbnailType.HeadShot, Enum.ThumbnailSize.Size150x150)
end)

local executorName = ""
pcall(function()
  if type(identifyexecutor) == "function" then
    executorName = tostring(identifyexecutor())
  end
end)

local connectRes, connectErr = api("connect", {{
  player = {{
    userId = lp.UserId,
    username = lp.Name,
    displayName = lp.DisplayName,
    avatarUrl = avatarUrl,
  }},
  game = gameInfo,
  executor = executorName,
}})

if not connectRes then
  warn("[RyzexDEX] เชื่อมต่อไม่สำเร็จ: " .. tostring(connectErr))
  return
end

print("[RyzexDEX] เชื่อมต่อแล้ว — " .. tostring(connectRes.message or "connected"))
for _, cmd in ipairs(connectRes.commands or {{}}) do
  dispatchCommand(cmd)
end

local sessionInvalid = false
local consecutiveNetErrors = 0
local lastPoll = 0

-- Heartbeat runs independently from polling, scanning and script execution.
task.spawn(function()
  while isActiveConn() and not sessionInvalid do
    waitFn(5)
    if not isActiveConn() or sessionInvalid then break end
    local res, err, status = api("heartbeat")
    if res then
      for _, cmd in ipairs(res.commands or {{}}) do
        if not isActiveConn() then break end
        dispatchCommand(cmd)
      end
    elseif status == 401 or status == 403 or status == 404 or status == 409 or status == 410 then
      warn("[RyzexDEX] การเชื่อมต่อสิ้นสุด: " .. tostring(err))
      sessionInvalid = true
      break
    end
  end
end)

while isActiveConn() and not sessionInvalid do
  local now = os.clock()
  local pollInterval = consecutiveNetErrors >= 3 and 4 or 2
  if now - lastPoll >= pollInterval then
    lastPoll = now
    local res, err, status = api("poll")
    if res then
      consecutiveNetErrors = 0
      for _, cmd in ipairs(res.commands or {{}}) do
        if not isActiveConn() then break end
        dispatchCommand(cmd)
      end
    elseif status == 401 or status == 403 or status == 404 or status == 409 or status == 410 then
      warn("[RyzexDEX] การเชื่อมต่อสิ้นสุด: " .. tostring(err))
      sessionInvalid = true
      break
    else
      consecutiveNetErrors = math.min(consecutiveNetErrors + 1, 20)
    end
  end
  waitFn(0.25)
end
"#
    )
}

pub fn render_studio_plugin_script(api_base: &str, token: &str) -> String {
    let loader_url = format!("{}/api/roblox/loader?token={}", api_base.trim_end_matches('/'), token);
    let api_url = format!("{}/api/roblox/agent", api_base.trim_end_matches('/'));
    format!(
        r#"--[[
  Ryzex DEX AI — Roblox Studio Plugin Wrapper
  วิธีติดตั้งใน Roblox Studio:
  1. บันทึกไฟล์นี้เป็น RyzexDexConnector.lua ในโฟลเดอร์ Plugins ของ Roblox Studio
  2. เปิด Game Settings -> Security -> Allow HTTP Requests = ON
  3. กดปุ่ม "Connect DEX AI" บนแถบ Plugins Toolbar
]]

local HttpService = game:GetService("HttpService")
local toolbar = plugin:CreateToolbar("Ryzex DEX AI")
local toggleBtn = toolbar:CreateButton("Connect DEX AI", "Connect Studio DataModel to local Ryzex DEX AI app", "rbxassetid://4458901886")

local running = false
toggleBtn.Click:Connect(function()
  if running then
    warn("[RyzexDEX] เชื่อมต่ออยู่แล้ว")
    return
  end
  running = true
  toggleBtn:SetActive(true)
  local ok, src = pcall(function()
    return HttpService:GetAsync("{loader_url}")
  end)
  if not ok then
    running = false
    toggleBtn:SetActive(false)
    warn("[RyzexDEX] ดึง loader ไม่สำเร็จ: " .. tostring(src))
    return
  end
  local fn, err = loadstring(src)
  if not fn then
    running = false
    toggleBtn:SetActive(false)
    warn("[RyzexDEX] โหลดสคริปต์ไม่สำเร็จ: " .. tostring(err))
    return
  end
  task.spawn(function()
    pcall(fn)
    running = false
    toggleBtn:SetActive(false)
  end)
end)

-- ═══ ที่เก็บสคริปต์: ส่งซอร์สสคริปต์ของเกมที่เปิดอยู่ใน Studio เข้าแอป ═══
-- ใช้กับเกม/เพลซของคุณเองที่เปิดแก้ไขใน Studio เท่านั้น (อ่านจาก .Source โดยตรง)
local scriptsBtn = toolbar:CreateButton("Send Scripts", "Send this place's scripts to the Ryzex DEX AI script store", "rbxassetid://4458901886")
local sending = false
local SKIP_ROOTS = {{ CoreGui = true, CorePackages = true }}
local MAX_BATCH_BYTES = 600000
local MAX_BATCH_COUNT = 60

local function postScripts(payload)
  local body = HttpService:JSONEncode({{ action = "scripts", token = "{token}", data = payload }})
  local ok, res = pcall(function()
    return HttpService:PostAsync("{api_url}", body, Enum.HttpContentType.ApplicationJson)
  end)
  return ok, res
end

scriptsBtn.Click:Connect(function()
  if sending then
    warn("[RyzexDEX] กำลังส่งสคริปต์อยู่")
    return
  end
  sending = true
  scriptsBtn:SetActive(true)
  task.spawn(function()
    local runId = tostring(os.time()) .. "_" .. tostring(math.random(100000, 999999))
    local list, seenPaths = {{}}, {{}}
    for _, d in ipairs(game:GetDescendants()) do
      local root = d
      while root.Parent and root.Parent ~= game do root = root.Parent end
      if d:IsA("LuaSourceContainer") and not SKIP_ROOTS[root.Name] then
        local okSrc, src = pcall(function() return d.Source end)
        if okSrc and type(src) == "string" then
          local path = d:GetFullName()
          if not path:find("^game%.") then path = "game." .. path end
          local n = (seenPaths[path] or 0) + 1
          seenPaths[path] = n
          if n > 1 then path = path .. " (" .. n .. ")" end
          table.insert(list, {{ path = path, name = d.Name, className = d.ClassName, source = src }})
        end
      end
    end
    local sent, failed = 0, false
    local batch, bytes = {{}}, 0
    local function flush(isLast)
      local ok, res = postScripts({{ run = runId, last = isLast, scripts = batch }})
      if not ok then
        warn("[RyzexDEX] ส่งสคริปต์ไม่สำเร็จ: " .. tostring(res))
        failed = true
      end
      batch, bytes = {{}}, 0
    end
    for i, item in ipairs(list) do
      if failed then break end
      if #item.source > 900000 then item.source = item.source:sub(1, 900000) end
      table.insert(batch, item)
      bytes += #item.source
      sent += 1
      if bytes >= MAX_BATCH_BYTES or #batch >= MAX_BATCH_COUNT then
        flush(false)
      end
    end
    if not failed then flush(true) end
    if not failed then
      print("[RyzexDEX] ส่งสคริปต์เสร็จ: " .. sent .. " ตัว")
    end
    sending = false
    scriptsBtn:SetActive(false)
  end)
end)
"#
    )
}

pub async fn get_loader(
    State(state): State<AppState>,
    Query(query): Query<LoaderQuery>,
) -> Response {
    let token = query.token.unwrap_or_default();
    if token.trim().is_empty() {
        return (StatusCode::BAD_REQUEST, "-- missing token").into_response();
    }
    match state.store.find_chat_by_token(token.trim()) {
        Ok(Some(_)) => {
            let script = render_loader_script(&state.effective_base_url(), token.trim());
            let mut resp = (StatusCode::OK, script).into_response();
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/plain; charset=utf-8"),
            );
            resp.headers_mut().insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("no-store"),
            );
            resp
        }
        Ok(None) => (StatusCode::UNAUTHORIZED, "-- invalid or expired token").into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, format!("-- error: {e}")).into_response(),
    }
}

pub async fn get_studio_plugin(
    State(state): State<AppState>,
    Query(query): Query<LoaderQuery>,
) -> Response {
    let token = query.token.unwrap_or_default();
    if token.trim().is_empty() {
        return (StatusCode::BAD_REQUEST, "-- missing token").into_response();
    }
    match state.store.find_chat_by_token(token.trim()) {
        Ok(Some(_)) => {
            let script = render_studio_plugin_script(&state.effective_base_url(), token.trim());
            let mut resp = (StatusCode::OK, script).into_response();
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/plain; charset=utf-8"),
            );
            resp
        }
        Ok(None) => (StatusCode::UNAUTHORIZED, "-- invalid or expired token").into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, format!("-- error: {e}")).into_response(),
    }
}

pub async fn post_agent(
    State(state): State<AppState>,
    Json(body): Json<AgentPayload>,
) -> Response {
    let chat = match state.store.find_chat_by_token(body.token.trim()) {
        Ok(Some(c)) => c,
        Ok(None) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "error": "invalid_or_revoked_token" })),
            )
                .into_response();
        }
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": e.to_string() })),
            )
                .into_response();
        }
    };

    let settings = state.store.get_settings().unwrap_or_default();

    match body.action.as_str() {
        "connect" => {
            let exec_name = body.executor.as_deref().unwrap_or("Roblox");
            let mut player = body.player;
            if let Some(ref mut p) = player {
                if !is_web_image_url(&p.avatar_url) {
                    p.avatar_url = resolve_roblox_avatar_url(&state, p.user_id)
                        .await
                        .unwrap_or_default();
                }
            }
            let updated = state
                .store
                .set_chat_connected(&chat.id, player.as_ref(), body.game.as_ref(), exec_name)
                .ok()
                .flatten();

            // สแกนอัตโนมัติตอนเชื่อมต่อ — แต่ข้ามถ้า (ก) มีผลสแกนของแมพนี้ที่ใหม่พอและครอบคลุมแล้ว
            // หรือ (ข) มีคำสั่งสแกนที่ยังรอผลอยู่ (กันสั่งซ้ำตอนสคริปต์เชื่อมต่อซ้ำหลายครั้ง)
            let mut scan_note = "เชื่อมต่อ Roblox สำเร็จ — ส่งคำสั่งสแกนไปยัง Roblox แล้ว รอข้อมูลสักครู่".to_string();
            let mut seeded = false;
            if settings.auto_scan_on_connect {
                let depth = settings.max_depth.clamp(1, 8);
                let nodes = settings.max_nodes.clamp(50, 1200);
                let reuse = state
                    .store
                    .try_reuse_scan(&chat.id, depth, nodes, settings.scan_cache_ttl_secs)
                    .ok()
                    .flatten();
                let inflight = state.store.find_inflight_scan(&chat.id, 30).ok().flatten();
                if let Some(r) = reuse {
                    seeded = r.seeded;
                    scan_note = format!(
                        "เชื่อมต่อ Roblox สำเร็จ — ใช้ผลสแกนเดิม (อายุ {} วินาที, {} nodes) ไม่ต้องสแกนซ้ำ",
                        r.age_secs, r.node_count
                    );
                } else if inflight.is_some() {
                    scan_note = "เชื่อมต่อ Roblox สำเร็จ — มีคำสั่งสแกนที่กำลังรันอยู่แล้ว รอข้อมูลสักครู่".to_string();
                } else {
                    let _ = state.store.enqueue_command(
                        &chat.id,
                        "scan",
                        json!({ "maxDepth": depth, "maxNodes": nodes }),
                    );
                }
            } else {
                scan_note = "เชื่อมต่อ Roblox สำเร็จ".to_string();
            }
            let commands = state.store.pop_queued_commands(&chat.id).unwrap_or_default();

            if let Some(ref c) = updated {
                state.emit("chat_updated", Some(&chat.id), json!(c));
                if seeded {
                    // snapshot ถูกคัดลอกจากผลสแกนของแมพเดียวกัน → แจ้ง UI ให้โหลดต้นไม้ใหม่
                    if let Ok(Some((fresh, Some(snap)))) = state.store.get_chat(&chat.id) {
                        state.emit(
                            "snapshot_updated",
                            Some(&chat.id),
                            json!({ "chat": fresh, "snapshot": snap }),
                        );
                    }
                }
                state.emit(
                    "banner",
                    Some(&chat.id),
                    json!({ "kind": "success", "message": scan_note }),
                );
            }

            (
                StatusCode::OK,
                Json(json!({
                    "ok": true,
                    "message": "connected",
                    "sessionCode": chat.session_code,
                    "commands": commands,
                })),
            )
                .into_response()
        }
        "poll" => {
            let prev_stale = chat
                .last_heartbeat_at
                .as_deref()
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .map(|t| {
                    chrono::Utc::now()
                        .signed_duration_since(t.with_timezone(&chrono::Utc))
                        .num_seconds()
                        >= 12
                })
                .unwrap_or(true);
            let ts = state.store.touch_heartbeat(&chat.id).ok().flatten();
            if prev_stale {
                if let Some(ts) = ts {
                    state.emit(
                        "heartbeat",
                        Some(&chat.id),
                        json!({ "chat_id": chat.id, "last_heartbeat_at": ts }),
                    );
                }
            }
            let commands = state.store.pop_queued_commands(&chat.id).unwrap_or_default();
            (
                StatusCode::OK,
                Json(json!({
                    "ok": true,
                    "commands": commands,
                })),
            )
                .into_response()
        }
        "heartbeat" => {
            let ts = state.store.touch_heartbeat(&chat.id).ok().flatten();
            let commands = state.store.pop_queued_commands(&chat.id).unwrap_or_default();
            if let Some(ts) = ts {
                state.emit(
                    "heartbeat",
                    Some(&chat.id),
                    json!({ "chat_id": chat.id, "last_heartbeat_at": ts }),
                );
            }
            (
                StatusCode::OK,
                Json(json!({
                    "ok": true,
                    "commands": commands,
                })),
            )
                .into_response()
        }
        "snapshot" => {
            let Some(snap) = body.data else {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "missing_snapshot_data" })),
                )
                    .into_response();
            };
            // depth/nodes ที่ใช้สแกนครั้งนี้ (อ่านจากคำสั่ง) — เก็บไว้ตัดสินว่าแคชครอบคลุมคำขอครั้งหน้าหรือไม่
            let (scan_depth, scan_nodes) = body
                .command_id
                .as_deref()
                .and_then(|id| state.store.get_command(id).ok().flatten())
                .map(|c| {
                    (
                        c.payload["maxDepth"].as_u64().unwrap_or(settings.max_depth as u64) as u32,
                        c.payload["maxNodes"].as_u64().unwrap_or(settings.max_nodes as u64) as u32,
                    )
                })
                .unwrap_or((settings.max_depth, settings.max_nodes));
            let outcome = match state.store.ingest_snapshot(&chat.id, &snap, scan_depth, scan_nodes) {
                Ok(o) => o,
                Err(e) => {
                    return (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(json!({ "error": e.to_string() })),
                    )
                        .into_response();
                }
            };
            let updated = outcome.chat.clone();
            if let Some(cmd_id) = body.command_id.as_deref() {
                let nodes = snap["stats"]["totalNodes"].as_u64().unwrap_or(0);
                let idx = outcome.index.clone().unwrap_or_default();
                if let Ok(Some(cmd)) = state.store.complete_command(
                    cmd_id,
                    true,
                    json!({
                        "totalNodes": nodes,
                        "changed": outcome.changed,
                        "added": idx.added,
                        "updated": idx.updated,
                        "removed": idx.removed,
                    }),
                ) {
                    state.emit("command_updated", Some(&chat.id), json!(cmd));
                }
            }
            if let Some(ref c) = updated {
                state.emit("chat_updated", Some(&chat.id), json!(c));
                if outcome.changed {
                    state.emit(
                        "snapshot_updated",
                        Some(&chat.id),
                        json!({
                            "chat": c,
                            "snapshot": snap,
                        }),
                    );
                }
                let message = match (&outcome.index, outcome.changed) {
                    (Some(idx), true) => format!(
                        "อัปเดต DEX Snapshot แล้ว — พบ {} instances ({}/{} services) · ใหม่ {} · แก้ไข {} · หายไป {}",
                        c.instance_count, c.accessible_services, c.total_services, idx.added, idx.updated, idx.removed
                    ),
                    _ => format!(
                        "สแกนแล้ว — แมพไม่มีการเปลี่ยนแปลง ({} instances) ไม่ได้เขียนข้อมูลซ้ำ",
                        c.instance_count
                    ),
                };
                state.emit(
                    "banner",
                    Some(&chat.id),
                    json!({ "kind": "success", "message": message }),
                );
            }
            (StatusCode::OK, Json(json!({ "ok": true }))).into_response()
        }
        "result" => {
            let ok_flag = body.ok.unwrap_or(false);
            let res_val = json!({
                "ok": ok_flag,
                "output": body.output.unwrap_or_default(),
                "error": body.error.unwrap_or_default(),
            });
            let mut is_agent_probe = false;
            if let Some(cmd_id) = body.command_id.as_deref() {
                if let Ok(Some(cmd)) = state.store.complete_command(cmd_id, ok_flag, res_val.clone()) {
                    is_agent_probe =
                        cmd.payload["filename"].as_str() == Some("agent_probe.lua");
                    state.emit("command_updated", Some(&chat.id), json!(cmd));
                }
            }
            if !is_agent_probe {
                let preview = |raw: &str, max_chars: usize| -> String {
                    let compact = raw.split_whitespace().collect::<Vec<_>>().join(" ");
                    if compact.chars().count() > max_chars {
                        let cut: String = compact.chars().take(max_chars).collect();
                        format!("{cut}...")
                    } else {
                        compact
                    }
                };
                state.emit(
                    "banner",
                    Some(&chat.id),
                    json!({
                        "kind": if ok_flag { "success" } else { "error" },
                        "message": if ok_flag {
                            let out = preview(res_val["output"].as_str().unwrap_or(""), 140);
                            if out.is_empty() {
                                "รันสคริปต์ใน Roblox สำเร็จ".to_string()
                            } else {
                                format!("รันสคริปต์สำเร็จ: {out}")
                            }
                        } else {
                            let err = preview(
                                res_val["error"].as_str().unwrap_or("unknown_error"),
                                180,
                            );
                            format!("รันสคริปต์ไม่สำเร็จ: {err}")
                        }
                    }),
                );
            }
            (StatusCode::OK, Json(json!({ "ok": true }))).into_response()
        }
        "scripts" => {
            // Studio plugin ส่งซอร์สสคริปต์ของเกมผู้ใช้เองมาเก็บเป็นชุดๆ
            let Some(data) = body.data else {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "missing_scripts_data" })),
                )
                    .into_response();
            };
            let pk = match state.store.place_key_of_chat(&chat.id) {
                Ok(Some(pk)) => pk,
                _ => format!("chat:{}", chat.id),
            };
            let items = data["scripts"].as_array().cloned().unwrap_or_default();
            let run = data["run"].as_str().unwrap_or("");
            let last = data["last"].as_bool().unwrap_or(false);
            match state.store.scripts_upsert(&pk, &items, run, last) {
                Ok(o) => {
                    if last {
                        state.emit(
                            "banner",
                            Some(&chat.id),
                            json!({
                                "kind": "success",
                                "message": format!(
                                    "เก็บสคริปต์แล้ว {} ตัว · ใหม่ {} · แก้ไข {} · เหมือนเดิม {} · ลบ {}",
                                    o.total, o.added, o.updated, o.unchanged, o.removed
                                ),
                            }),
                        );
                    }
                    (
                        StatusCode::OK,
                        Json(json!({
                            "ok": true,
                            "total": o.total,
                            "added": o.added,
                            "updated": o.updated,
                            "unchanged": o.unchanged,
                            "removed": o.removed,
                        })),
                    )
                        .into_response()
                }
                Err(e) => (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({ "error": e.to_string() })),
                )
                    .into_response(),
            }
        }
        other => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": format!("unknown_action: {other}") })),
        )
            .into_response(),
    }
}
