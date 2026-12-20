# Roblox cutscene direction (film grammar + anime impact)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev). Triggers: "คัตซีน", "cutscene", "ฉากต่อสู้อนิเมะ", "intro", "boss reveal"._

Storyboard first (one line per shot: size, angle, move, duration, what changes), then build in-engine with `CurrentCamera` (`CameraType = Scriptable`), `TweenService` for moves, and restore the camera when done.

## Lens and FOV (vertical FOV in Roblox)
Default gameplay camera = 70 (gameplay look, not cinema). Cinematic shots live between 6 and 46: 24 mm ~46 (energetic close fights), 35 mm ~32 (most exchanges), 50 mm ~23 (mediums, dialogue), 85 mm ~14 (close-ups), 135 mm ~9 (compressed eye close-ups). Distance to frame an object `h` studs tall: `d = h / (2*tan(FOV/2))`.

## Shot sizes (R6 character ~5 studs tall)
Extreme wide (frame 60 studs: place/scale) | Wide (14: sets the 180 line, first shot of a fight) | Full (6.5: whole moves, kicks) | Medium wide (4: body language) | Medium (2.8: dialogue) | Medium close (1.9: emotion) | Close-up (1.3: pain, resolve) | Extreme close (0.5: eyes before the strike) | Insert (an object: falling petal, sheath).

## Angles
Eye level = neutral (~4.6 studs above feet) | Low (1-2 studs off ground, pitch up 15-35) = power | High (pitch down 20-45) = weak/beaten | Worm's eye = awe | Dutch (roll 10-25 for ONE beat) = unease | Over-the-shoulder = with one fighter facing the other | POV (hide the head) | Profile two-shot = equals facing off. **Camera height follows power:** low on whoever holds it, high on whoever is losing; a reversal is ONE move high -> low.

## Cutting rules
Cut on action; respect the 180-degree line (keep both fighters on the same screen sides unless you deliberately cross it with a neutral shot); change shot size by at least ~2 steps or angle by ~30 degrees between cuts (otherwise it reads as a jump cut / teleport); a beat = a value change (winning -> losing); hold the shot just long enough to read (wide 2-3 s, close 0.7-1.5 s, impact frames a few frames).

## A fight is a story
Establish (wide) -> tension (mediums, eyes) -> exchange (alternating, speeding up) -> reversal (the high/low flip) -> big hit (impact) -> aftermath (wide, silence). Do not animate everything at the same speed: contrast slow and fast.

## Anime impact toolkit -> engine
Hit-stop (freeze animation tracks 60-120 ms, see roblox-game-feel) | impact frame (1-3 frames of white/black ColorCorrection flash) | speed lines (UI beams/ImageLabel or particle emitters aimed along motion) | camera shake (decaying) | FOV punch | slow-motion (lower `AnimationTrack:AdjustSpeed`, keep camera moving) | beams/auras (Beam/ParticleEmitter, neon) | destruction (Debris + unanchored parts, short lifetime) | ragdoll the victim | layered sound (whoosh + impact + low boom).

## Game cutscene rules
Make it skippable (hold a key / button), never lock input forever (failsafe timeout), restore camera, FOV, `CameraType`, lighting changes and any hidden UI/humanoid state afterwards even on error (`pcall` + cleanup), hide the player's HUD for cinematics, play it client-side from a server trigger, and let late-joining players skip it.
