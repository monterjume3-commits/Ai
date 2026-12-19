--[[
  RyzexDEX connector — ตัวเลือก: รองรับหลาย connection + ตรวจสอบอุปกรณ์ (WIP)
  ไฟล์นี้เป็น "ตัวเลือก" ไม่ได้ถูกใช้โดย backend อัตโนมัติ
  ตัวที่ใช้งานจริงคือ render_loader_script() ใน src/roblox_bridge.rs

  TODO (แก้ภายหลัง):
   - สคริปต์ยังไม่สมบูรณ์ ขาด loop poll/ส่งผลลัพธ์ (ส่วนหลัง readProps)
   - api() ต้องส่ง connId และ deviceId มาใน extra ไม่งั้น __conns[nil] จะ error
   - ใส่ TOKEN จริงเฉพาะตอนใช้งาน อย่า commit token ขึ้น GitHub
]]

local API_URL = "http://127.0.0.1:18840/api/roblox/agent"
local TOKEN = "YOUR_RBT_TOKEN" -- ใส่ token จากหน้าแชต (rbt_...)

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

local __connKey = "__RYZEX_DEX_AI_CONN_" .. TOKEN
local __conns = {}

local function isActiveConn(connId, deviceId)
  return __conns[connId] and __conns[connId][deviceId] == true
end

local function addConn(connId, deviceId)
  if not __conns[connId] then
    __conns[connId] = {}
  end
  __conns[connId][deviceId] = true
end

local function removeConn(connId, deviceId)
  if __conns[connId] then
    __conns[connId][deviceId] = nil
  end
end

local function httpPost(payload)
  local ok, res = pcall(function()
    return requestFn({
      Url = API_URL,
      Method = "POST",
      Headers = {
        ["Content-Type"] = "application/json",
        ["Accept"] = "application/json",
      },
      Body = HttpService:JSONEncode(payload),
    })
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
  local payload = extra or {}
  payload.action = action
  payload.token = TOKEN
  local connId = payload.connId
  local deviceId = payload.deviceId
  if not isActiveConn(connId, deviceId) then
    addConn(connId, deviceId)
  end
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
    return { x = round2(value.X), y = round2(value.Y), z = round2(value.Z) }
  end
  return nil
end

local function readProps(inst)
  local props = {}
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
  return props
end
