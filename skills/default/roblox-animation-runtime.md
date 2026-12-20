# Roblox animation (author, load, play, debug)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev). Triggers: "แอนิเมชัน", "ท่าตี", "emote", "R6 R15", "animation ไม่เล่น"._

## Pick the rig first
R6 (6 parts, Motor6D joints, no IK) vs R15 (15 parts, more joints). An animation made for one rig will not play correctly on the other. Check with a probe: `humanoid.RigType`.

## Playing animations (current API)
```lua
local animator = humanoid:FindFirstChildOfClass("Animator") or Instance.new("Animator", humanoid)
local anim = Instance.new("Animation"); anim.AnimationId = "rbxassetid://ID"
local track = animator:LoadAnimation(anim)   -- NOT Humanoid:LoadAnimation (deprecated)
track.Priority = Enum.AnimationPriority.Action
track:Play(0.1)
```
- Load ONCE per character and reuse the track; reloading every attack leaks tracks.
- Play on the client that OWNS the character for responsiveness, and let the server decide the gameplay consequence; animations on the server replicate to everyone.
- Wait for `track.IsPlaying`/`track.Length` > 0 before reading length (it can be 0 until loaded). Use `track:GetMarkerReachedSignal("Hit")` for hit frames instead of `task.wait(0.3)`.

## Priorities & looping
Core < Idle < Movement < Action < Action2/3/4. Idle/walk = Idle/Movement; attacks = Action; finishers/emotes that must win = Action2+. Set `track.Looped` for idle/run; non-looped tracks end on their own (listen to `Stopped`).

## Ownership / permissions (why it "doesn't play")
- An animation must be owned by the SAME creator as the game (user or group) or be a public Roblox animation; otherwise it silently fails to load.
- Wrong rig type, wrong priority (overridden by a higher one), bad id, or the character isn't loaded yet.
- Animations uploaded from a tool may be moderated for a while after upload.
Diagnose with a probe: print `track.Length`, `track.IsPlaying`, `track.Priority`, `animator:GetPlayingAnimationTracks()`.

## Making an animation
Pose spec: list keyframes (time, joint rotations in degrees), hold poses 1-3 frames for impact, use anticipation (pull back) -> strike (fast) -> follow-through -> recovery (ease out). Strong readable silhouette, exaggerate the key pose, ease in/out except the strike. Use Roblox's Animation Editor plugin (or the user's Blender/Moon Animator flow) and upload, then reference the id. For R6 punches/swings, the strike should land in 3-5 frames at 60 fps with a 60-120 ms hit-stop on contact.

## Procedural motion
Tween Motor6D `C0`/`Transform` for simple gestures (wave, look-at-head). Reset to the original C0 on cleanup. Use `Humanoid.MoveDirection` to blend lean; avoid fighting the default Animate script (replace the specific `Animate` StringValue ids instead of removing the script).

## Debug checklist
Is the Animator there? Is the rig type right? Is the owner right? Is the priority right? Is the track kept alive (not garbage-collected)? Is another script stopping it (`StopAnimations`, state changes)?
