# Roblox sound effects by asset id (verified before use)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev). Triggers: "เสียง", "SFX", "เพลงประกอบ", "ใส่เสียงยิง"._

Free Creator Store audio plays in your game with no upload, no API key and no Open Cloud audio quota. The work is search + verify, not generate.

## The rule
**A listing is a claim. `Sound.TimeLength` is a measurement. Never gate on a claim.** Toolbox listings can show duration 0 for a real half-second sound. So: find candidates, then PROVE each in the live game with a probe before wiring it.

## Steps
1. Write the ROLES the game needs (footstep, hit, UI click, pickup, jump, ambient loop, music), one line each.
2. Find candidates: `web_search`/`web_fetch` of the Creator Store marketplace (create.roblox.com/store/audio), or ask the user for ids. Prefer clearly-licensed free items with plenty of votes; note artist/name.
3. Verify each candidate with `run_luau_probe`:
```lua
local s = Instance.new("Sound"); s.SoundId = "rbxassetid://ID"; s.Parent = workspace
local t0 = os.clock()
repeat task.wait() until s.IsLoaded or os.clock() - t0 > 5
print(ID, "loaded:", s.IsLoaded, "len:", s.TimeLength); s:Destroy()
```
Loaded + a plausible `TimeLength` for the role (hit 0.1-0.8 s, click < 0.3 s, ambience loop > 5 s) = pass. Reject anything not loaded (private/moderated/removed).
4. Wire them through ONE module (a SoundBank: role -> id list + volume), play with `SoundService:PlayLocalSound` for UI or a pooled `Sound` parented to a Part/Attachment for 3D, vary pitch slightly (`PlaybackSpeed` 0.95-1.05) and pick randomly among 2-3 variants so repeated sounds don't fatigue.
5. Mix: put sounds in `SoundGroup`s (Music / SFX / UI / Ambience) with a volume slider in settings; keep music ~ -12 dB under SFX; never exceed Volume 1 without a reason; `RollOffMaxDistance` for 3D sounds.

## Gotchas
- Audio ids that fail to load in someone else's published game may be permission-restricted: test in the real game, not only an unsaved place.
- Don't preload everything (`ContentProvider:PreloadAsync` only the first-minute sounds).
- Footsteps: trigger from animation markers or `Humanoid.Running` speed, not a timer.
- Never use copyrighted music; unknown licences get a game flagged.
