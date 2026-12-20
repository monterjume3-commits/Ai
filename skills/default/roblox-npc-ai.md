# Roblox NPC & bot AI (decide in pure logic, move in Roblox)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev). Triggers: "ศัตรู", "NPC เดินเอง", "บอทแทนผู้เล่น", "pathfinding"._

For anything that walks on its own: enemies, guards, pets, teachers, and **bots that stand in for players** so a round can start on a near-empty server (a game that needs other people should fill with bots).

## Split the work
| Brain (pure data in, intent out) | Driver (Roblox side) |
|---|---|
| states, timers, awareness, last-known position, hysteresis | finds nearest player, cone + raycast -> `canSee` |
| think interval from distance, how many bots to add/remove | PathfindingService, waypoints, `Humanoid:MoveTo` |
| intent: Stand / MoveTo(x,z,run) / Attack(target) | executes intent, owns attack consequences, cleanup |
Brain input = plain numbers (`x, z, targetX, targetZ, canSee, stuck, pathFailed, health`) + `dt`. No `os.clock()`, no unseeded random (seed it so behaviour is replayable). **Death overrides everything; every other transition waits `MinStateTime`.** A dead brain stays dead; make a new brain on respawn.

## Pick the model
FSM (2-6 states, start here) -> hierarchical FSM (shared exits like Stunned/Dead) -> utility scoring (graded choices, usually INSIDE one state e.g. pick a target) -> behaviour tree (many prioritized interruptible behaviours) -> GOAP (only if a BT can't say it). Use hysteresis (enter chase at 40 studs, leave at 55) so NPCs don't flicker between states.

## Pathfinding facts
- ONE `Path` per NPC, reused; `PathfindingService:CreatePath({AgentRadius=2, AgentHeight=5, AgentCanJump=true, AgentCanClimb=false, WaypointSpacing=4})`, bigger radius for big bosses.
- `Path:ComputeAsync` YIELDS: run it in `task.spawn`, and drop the result if a newer request or a despawn happened (keep a generation counter).
- Check `Path.Status == Enum.PathStatus.Success`; waypoint 1 is where the NPC already stands: start at 2.
- `Humanoid:MoveTo` times out after ~8 s: re-issue per waypoint and treat `MoveToFinished(false)` as a failure.
- Handle `Path.Blocked`; detect "stuck" (position barely changes over a window) and repath or give up.
- Straight line with a raycast when nothing is in the way; use the path only when blocked (cheaper).

## Server ownership & budget
- Set network ownership of NPC parts to the server (`SetNetworkOwner(nil)`) so a nearby player can't drive them or exploit them.
- Think budget by distance: near = every frame/0.1 s, far = 1 s, very far = sleep. Never run path computation for every NPC every frame.
- Cap total NPC count; despawn/pool far ones; clean up every connection when one is destroyed (Maid list).
- Guard EACH NPC's update with `pcall` so one broken NPC doesn't stop the tick.

## Perception
Vision = distance + angle cone + raycast that ignores the NPC itself. Add a short memory (go to the last known position, then give up after N seconds) and a reaction delay so it feels fair. Hearing = distance threshold on loud events.

## Bots standing in for players
Fill empty seats instantly when the round starts, remove one bot per human that joins, give bots a deliberate skill level (miss sometimes, react in 0.3-0.6 s), and never let bots earn real rewards/leaderboards.

## Check it
After building, spawn one NPC with a probe, watch it path, kill it, respawn it, and confirm no leftover connections/instances. Say plainly what you did not watch.
