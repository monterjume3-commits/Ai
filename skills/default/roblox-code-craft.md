# Roblox Code Craft (server authority, silent-failure traps)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev). No shell here: verify with `run_luau_probe`, `inspect_live_*`, `list_live_remotes`._

Most Roblox bugs look right, throw nothing, and quietly do the wrong thing. Write defensively and PROVE with a probe before saying "fixed".

## Standing rules
1. **Server owns the game, client owns the display.** Health, inventory, score, purchases, damage, spawning, anti-cheat = server. Input, camera, local UI, effects = client.
2. **Every value from a client is a request.** Validate type -> range -> ownership BEFORE it changes anything:
```lua
remote.OnServerEvent:Connect(function(player, target)
	if typeof(target) ~= "Vector3" then return end
	local root = player.Character and player.Character.PrimaryPart
	if not root or (target - root.Position).Magnitude > MAX_REACH then return end
	-- only now is it a fact
end)
```
3. **Cosmetics never break gameplay.** Effects fail inert, each in its own `pcall`, but NEVER silently: `local ok, err = pcall(f); if not ok then warn("[Fx] "..tostring(err)) end`.
4. **Every tunable in one Config table** (speeds, prices, cooldowns, ranges). A balance pass = data edit, not code edit.
5. **Pure logic separate from Instances.** Rules that take numbers and return numbers are easy to test with a probe; keep Instance work at the edges.
6. **Fast-movement exception:** movement may be client-authoritative (server movement feels bad) but its CONSEQUENCES (score, elimination, rewards) stay on the server.

## Silent traps (symptom -> cause)
- **Feature does nothing, sender says it fired** -> a remote has THREE ends (sender, server relay, receiver). Changed args at one end = the untouched middle drops packets silently. Check arity at all three.
- **Client `WaitForChild` returns nil forever** -> remote created lazily inside a handler. Create every RemoteEvent at server start. Never wire input after a network wait; `task.spawn` the wait.
- **HUD missed the join state** -> a RemoteEvent fired before any listener is queued for the FIRST handler only. Use ONE client module that connects early and replays latest state to every subscriber; re-send state a few seconds after join.
- **Player joined twice / second save overwrote first** -> a join path that yields. Set the `joining[player]` guard BEFORE the first yield; also loop `Players:GetPlayers()` once at startup (PlayerAdded never fires for players already in).
- **Weak table keyed by Instances loses live entries** (`__mode="k"`). Use a strong table and clean on `Destroying`/`AncestryChanged`.
- **Grounded Humanoid brakes scripted velocity** (240 Hz state machine wins; `WalkSpeed=0` is itself a brake; `ChangeState(Freefall)` is overridden). Only `Humanoid:SetStateEnabled(Running,false)` holds, WITH a guaranteed restore (`task.delay` set up before the impulse) or the player can never walk again.
- **Ragdoll goes rigid** -> you wrote velocity to every limb. Steer the core assembly only.
- **One bad item kills the whole tick** -> a bare `while true` dies on first error; a guarded loop still aborts the rest. `pcall` PER ITEM inside the loop.
- **`ScaleTo` on a MeshPart throws** (Model method only). MeshParts scale via `.Size`.
- **Name collision:** a field `self.Foo` and method `:Foo()` resolve to the function. Prefix state with `_`.
- **A check that cannot find its target must FAIL, not pass** (nil read is a failure, not zero).
- **Never run an unbounded loop in a probe** (find/replace whose output contains its own search text runs forever). Bound every loop; yielding probes lose output, so use `task.delay` and return immediately.
- **Never bind an action to right-click** (it rotates the camera).

## Anti-patterns -> instead
`wait()/spawn()/delay()` -> `task.wait/spawn/delay/defer` | hardcoded numbers -> Config | bare-string remote names -> declare all names in ONE module | client-stored state -> server | `require` in a loop -> cache | unbounded Heartbeat work -> budget it or use CollectionService tags | `Humanoid:LoadAnimation` -> `Animator:LoadAnimation` | `SetPrimaryPartCFrame` -> `PivotTo`.

## Before claiming done
Re-read the real instance paths/remotes with tools (never invent them), run a small probe that exercises the changed path, read the output. Say plainly what you did NOT verify.

Related skills (call `use_skill` by name): roblox-datastores, roblox-purchases, roblox-performance, roblox-npc-ai, roblox-game-feel.
