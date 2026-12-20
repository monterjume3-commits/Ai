# Roblox game feel: hit-stop, camera, input, combat timing
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev). Triggers: "ตีแล้วไม่มันส์", "game feel", "กล้อง", "คอมโบ", "ปุ่มบนมือถือ"._

Juice is DISPLAY. The server decides that a hit landed, how hard and which way it pushes; the client makes it feel like that. Every effect fails inert (pcall + warn).

## Impact tiers (one call per landed hit, not per body part)
| Tier | Camera shake | Hit-stop | FOV punch | Flash | Use |
|---|---|---|---|---|---|
| Light | 0.15 | none | - | - | chip damage, blocked hits |
| Medium | 0.4 | ~65 ms | - | - | normal combo hits |
| Heavy | 0.8 | ~120 ms | +6 deg | yes | finisher, slam, ultimate |
Keep hit-stop 60-150 ms: longer reads as lag, not impact. Always honour player settings to reduce/disable shake and flash.

## Hit-stop that survives overlapping hits
Roblox has no global time scale. Freeze with `AnimationTrack:AdjustSpeed(0)` on the playing tracks of attacker and victim, then restore. In a combo two hits arrive 30 ms apart, so: keep a per-character counter/timer, extend (don't stack) the freeze, store the original speed ONCE, and restore only when the last freeze ends. Always restore on death/despawn.

## Camera
One gameplay camera driver (follow, shoulder, lock-on, recoil) with a single owner of `Camera.CFrame` each frame (`RunService:BindToRenderStep` at `Enum.RenderPriority.Camera.Value + 1`). Recoil/shake = additive offsets that decay to zero (no drift). When a cutscene or VFX camera takes over, hand off cleanly and restore `CameraType`/FOV after. Default FOV 70; cinematic shots use ~6-46.

## Input = actions, not keys
Define actions (Attack, Dodge, Interact, Jump) once, bind them to keyboard, gamepad and touch together (`ContextActionService` or `UserInputService`), switch the on-screen hints when `UserInputService.PreferredInput`/last input changes, support rebinding. Never bind to right-click (it rotates the camera). Check `processed` (gameProcessedEvent) so typing in chat doesn't attack. A control that needs the player to hold still first is a bug: start the action on the first movement. Touch buttons: big (>= 44 px), thumb-reachable, away from the thumbstick.

## Combat timing as data
Each move = windows in seconds: **anticipation -> active -> recovery -> cancel window**. The server validates hits against the ACTIVE window only (plus a small latency allowance), applies cooldowns, and rate-limits attack remotes. Put all numbers in Config. A move that "feels bad" is solved by editing windows, not code. Add a short input buffer (~0.1-0.2 s) so a press during recovery fires when allowed.

## Feel bug workflow
Don't guess. Record the user's real input through a passive client probe (press position, `processed`, time to first movement, per-frame camera step), read it back, and fix what the log shows.
