# Roblox DataStores (saves that don't lose or duplicate data)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev)._

Every DataStore call is a network request: it can fail, be throttled, or race another server. The bug shape is always "nothing errors, the wrong snapshot quietly wins".

## One writer
Exactly ONE module touches `DataStoreService`. Others get the loaded profile table from it and change it in memory; it decides when to write. Before writing new save code, search the game for `DataStoreService`, `GetDataStore`, ProfileStore/ProfileService. If one exists, extend it - never add a second writer (top cause of rollbacks).

## Rules
1. Key by UserId: `"Player_"..player.UserId` (names change).
2. `pcall` every call. A failed LOAD is a network failure, not a new player: mark the session "not loaded" and REFUSE to save it, or defaults overwrite real progress. Gate saves on "load succeeded", not "load didn't fail".
3. Load on PlayerAdded; save on PlayerRemoving, in `game:BindToClose`, and on an autosave timer (60-120 s). Never save on every value change.
4. Write with `UpdateAsync` + a session lock. Any `SetAsync` on a player key needs a written reason.
5. The `UpdateAsync` callback is PURE: cannot yield, may run more than once, returning nil cancels. Never grant items/fire remotes/increment counters inside it.
6. In PlayerRemoving read everything you need BEFORE the first yield.
7. Only JSON-like data persists (numbers, strings, booleans, tables with string or sequential keys). Convert Vector3/CFrame/Color3/Instances to plain tables. NaN/inf don't survive: sanitize numbers before saving.
8. Loop `Players:GetPlayers()` once at startup.

## Session lock (one server owns a key at a time)
```lua
-- decision is pure; call inside UpdateAsync as one line
local function claim(record, sessionId, now, lease)
	local out = record and table.clone(record) or {}
	local lock = out.lock
	if lock and lock.owner ~= sessionId and now - lock.at < lease then return nil end -- another live server holds it
	out.lock = { owner = sessionId, at = now }
	return out
end
local function save(record, sessionId, now, data, release)
	if not record or not record.lock or record.lock.owner ~= sessionId then return nil end -- ownership lost: NEVER write
	return { data = data, lock = if release then nil else { owner = sessionId, at = now } }
end
```
Claim on load (retry with backoff if nil, then kick/decline); save with `save`; final save on leave uses `release = true`. Use `game.JobId` (+ a counter) as sessionId.

## Schema
Keep `defaults`, `migrate(oldData)` (version number in the data), `sanitize(data)` as pure functions. New fields get a default in `migrate`; never delete fields.

## Budgets & leaderboards
Requests per minute scale with player count; batch changes, don't spam. Leaderboards: `OrderedDataStore` + `GetSortedAsync`, written occasionally (not per tick), read on a timer and cached.

## Debug checklist
Loads twice -> missing lock or join guard. Loses data -> saved after failed load. Duplicates after teleport -> no lock / lease too short. "Too many requests" -> saving per change or per player per tick.
