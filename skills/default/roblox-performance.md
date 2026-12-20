# Roblox performance (measure first)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev)._

Every performance guess made without a measurement has a good chance of being backwards.

## Loop
1. Turn the complaint into a number: 60 FPS = 16.67 ms/frame, 30 FPS = 33.3 ms. The SERVER also runs at 60 Hz: 16.67 ms for every player at once.
2. Find a repeatable worst case (full server, biggest fight, densest area).
3. Decide WHICH machine is slow, then fix the single biggest cost. Prefer doing LESS work (run less often, skip what is far, cache) over polishing a hot line.
4. Re-measure the same scene 3 times; keep or revert on numbers.
5. Report: scene, device, before/after (average + worst frame in ms), bottleneck, fix. Say what was measured in Studio vs what needs a real phone.
Read milliseconds, not FPS (the cap hides everything under 16 ms). Studio is not the device: test a mid-range phone.

## Which side
| Symptom | Side | Look at |
|---|---|---|
| Low FPS on some devices only | client render/scripts | MicroProfiler on that device |
| Everyone lags, actions land late, rubber-banding | server | server stats, server MicroProfiler |
| Smooth FPS, one player's actions late | network | Developer Console Network, payload sizes |
| Fine 10 min then worse | memory leak | Memory tab trend over 10-15 min |
| One hitch when an effect/area first appears | first-use loading | preload / pool |

## Tools
MicroProfiler (Ctrl+F6; label code with `debug.profilebegin("Name") ... debug.profileend()`, no yield between); Script Profiler; Developer Console (F9: Memory, Scripts, Network, server stats); `Stats` service (`HeartbeatTimeMs`, `PhysicsStepTimeMs`, `InstanceCount`, `DataSendKbps`, `Stats:GetTotalMemoryUsageMb()` - a nil read is a failure, not zero).
Measure the server heartbeat: count `RunService.Heartbeat` steps over 10 s and keep the worst `dt`; rate well under 60 or worst dt > 50 ms = server-bound. A probe can do this and print one tagged line.

## Usual fixes
- Heartbeat/RenderStepped loops: budget them, skip far-away entities, batch, use tags (`CollectionService`) instead of scanning `GetDescendants` each frame.
- Don't create/destroy per hit: pool effects and projectiles. Cap particle counts and light counts.
- Network: send deltas not full state, throttle remotes, never fire per-frame from client to server without a rate limit; use attributes for slow-changing replicated values.
- Physics: anchor what doesn't move; set `CanCollide/CanTouch/CanQuery` false on decoration; simplify collision fidelity (`Box`/`Hull`); fewer unanchored assemblies; use collision groups.
- Memory: disconnect connections on cleanup (a Maid/Trove list), destroy instances, avoid caches that only grow, enable `StreamingEnabled` for big maps.
- Mobile: smaller textures, fewer transparent layers, fewer Beams/Trails/lights, avoid per-frame UI rewrites.
