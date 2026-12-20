# Roblox map & level design (with real movement numbers)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev). Triggers: "ออกแบบแมพ", "ด่าน", "obby", "arena", "lighting"._

## Movement numbers (derive, don't guess)
`apex = v0^2 / (2g)`, `airtime = 2*v0 / g`, `distance = speed * airtime`, fall time `sqrt(2h/g)`. Stock Roblox: gravity 196.2, JumpPower 50 -> jump apex ~6.4 studs, level walking jump ~8 studs at WalkSpeed 16. If the game changes gravity/JumpPower/WalkSpeed, RECOMPUTE every gap and ledge and name the profile the map is built against. Read the live values with `run_luau_probe` (`workspace.Gravity`, `Humanoid.JumpPower`/`JumpHeight`, `WalkSpeed`).
When the landing is HIGHER than takeoff: `t = (v0 + sqrt(v0^2 - 2*g*dy)) / g`, `range = speed * t`; if the root is negative the height can't be gained. Design gaps at ~70-80% of the max so players aren't pixel-perfect. A gap that is crossable only with sprint/slide is a design decision, not a default.

## Layout
- **Triangle rule:** every point of interest (POI) should connect to the others in triangles -> always more than one route.
- **~40 s between POIs** at walk speed is a CEILING (16 studs/s = 640 studs); farming/hub maps want 8-16 s (120-250 studs).
- **Spheres of interest:** circle each POI; where circles overlap put secondary content (cabin, well, camp).
- **Workflow:** block out POIs -> biome borders -> main paths -> overlaps -> in-between spots -> playtest travel time -> indirect paths -> loot. Decide POIs first; the outline is a consequence.
- **Landmarks:** distinct, with a vertical element; at corners not mid-block; each zone has its own palette (color is the cheapest zone separator).
- **Main paths** broad, clearly defined, wide entrance (narrow entrances read as "not this way").
- **Verticality** gives vantage points, landmarks, cover and focal points at once.
- **Cover** hides information but must leave the player vulnerable (a wall you can hide behind forever is a hole in the map).
- **Whiteboard test:** you can sketch the map from memory after one visit = readable.

## Greybox first
Block out with plain parts, playtest the loop, only then dress. Every spawn, kill plane and checkpoint is placed on purpose. Verify reachability: from each spawn can the player reach every objective without leaving the intended route? Probe with `PathfindingService` or step through jumps by the numbers.

## Lighting (apply with a probe, set values in this order)
- Atmosphere does NOTHING without a `Sky` in Lighting: always add one.
- Atmosphere density is strong: outdoor presets sit around 0.08-0.15 (0.36 with Haze 1.7 turned a map into a fog bank).
- A saturated `ColorCorrectionEffect.TintColor` multiplies the whole frame: keep it near-white unless a strong grade is intended.
- `Lighting.Technology` can't be set from some contexts: tell the user to set `Future` in Studio (textured materials look flat without it).
- Presets: stylised day (bright cartoon, default), golden hour (low warm sun, long shadows - best thumbnail), flat cartoon (needs `CastShadow` off on parts), overcast (judge form not mood), moonlit (needs light sources IN the map or it's just dark).

## Budgets
Cap parts (merge static decoration into MeshParts/unions where sensible), set `CanCollide/CanQuery/CanTouch` false on decoration, enable StreamingEnabled for large maps, and test on a phone.
