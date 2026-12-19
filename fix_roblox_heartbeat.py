#!/usr/bin/env python3
from pathlib import Path
import sys

path = Path("src/roblox_bridge.rs")
if not path.is_file():
    print("ไม่พบ src/roblox_bridge.rs — กรุณารันสคริปต์จากโฟลเดอร์หลักของโปรเจกต์")
    sys.exit(1)

source = path.read_text(encoding="utf-8")
needle = "local gameInfo = {{"
dispatcher = '''-- Run commands in separate scheduler tasks. Large scans and script execution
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

'''
# Change the existing connect/poll/heartbeat call sites before inserting the
# dispatcher, so its own protected handleCommand call is not rewritten.
source = source.replace("pcall(handleCommand, cmd)", "dispatchCommand(cmd)")

if "local function dispatchCommand(cmd)" not in source:
    if needle not in source:
        print("ไม่พบตำแหน่งแทรก dispatcher; ไม่มีการแก้ไขไฟล์")
        sys.exit(1)
    source = source.replace(needle, dispatcher + needle, 1)

old_loop = '''local lastHeartbeat = os.clock()
local lastPoll = 0
local consecutiveNetErrors = 0

while isActiveConn() do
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
      break
    else
      consecutiveNetErrors = math.min(consecutiveNetErrors + 1, 20)
    end
  end
  if not isActiveConn() then break end
  if now - lastHeartbeat >= 15 then
    lastHeartbeat = now
    local res, err, status = api("heartbeat")
    if res then
      consecutiveNetErrors = 0
      for _, cmd in ipairs(res.commands or {{}}) do
        if not isActiveConn() then break end
        dispatchCommand(cmd)
      end
    elseif status == 401 or status == 403 or status == 404 or status == 409 or status == 410 then
      warn("[RyzexDEX] การเชื่อมต่อสิ้นสุด: " .. tostring(err))
      break
    else
      consecutiveNetErrors = math.min(consecutiveNetErrors + 1, 20)
    end
  end
  waitFn(0.25)
end'''
new_loop = '''local sessionInvalid = false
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
end'''
if old_loop in source:
    source = source.replace(old_loop, new_loop, 1)
elif "local sessionInvalid = false" not in source:
    print("ไม่พบ loop เดิมที่คาดไว้; ไม่มีการเขียนไฟล์")
    sys.exit(1)

backup = path.with_suffix(path.suffix + ".bak")
if not backup.exists():
    backup.write_text(path.read_text(encoding="utf-8"), encoding="utf-8")
path.write_text(source, encoding="utf-8")
print("แก้ไข src/roblox_bridge.rs สำเร็จ (สำรองไฟล์เดิมไว้ที่ src/roblox_bridge.rs.bak)")
print("- Scan / Execute / Ping ทำงานแยก task ไม่บล็อก loop")
print("- Heartbeat แยก worker และส่งทุก 5 วินาที")
print("- Poll ยังทำงานทุก 2 วินาที และปรับเป็น 4 วินาทีเมื่อเครือข่ายผิดพลาด")
print("ขั้นต่อไป: ตรวจ diff, รันทดสอบ แล้วค่อย commit/push")
