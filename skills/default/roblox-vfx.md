# Roblox VFX, headless (anime moves, slashes, beams, impacts, auras, ultimates)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev). Triggers: "VFX", "เอฟเฟกต์", "ท่าไม้ตาย", "slash", "beam", "aura", "ระเบิด". Needs TERMINAL mode + Python 3 (numpy, scipy, Pillow); Blender and Node for meshes/kits._

Scripts: `$RYZEX_SKILLS_DIR/roblox-vfx/` (PowerShell `$env:RYZEX_SKILLS_DIR`). Full original (very long, 1600+ lines): `read_file` with `max_chars` on `$RYZEX_SKILLS_DIR/roblox-vfx/SKILL.md`, jump to the section you need. Two routes: AUTHOR (normal, looks professional, all assets are yours) and HARVEST (fast prototypes from a pack you own). Harvested packs are a REFERENCE to learn from, never shipped or sampled.

## First run (once per machine): build the generated library
The 2,000+ textures and the meshes are generated, not shipped (about 250 MB, a few minutes):
```
cd "$RYZEX_SKILLS_DIR/roblox-vfx/sim/tex" && python make_textures.py && python make_magic_tex.py && python make_painted.py
cd lib && python build_library.py
cd ../../mesh && blender -b -P make_meshes.py && blender -b -P make_props.py && blender -b -P make_dragon.py
cd ../tex && python make_prop_tex.py
```
Run `build_library.py` from the file, not stdin. Needs `pip install numpy scipy pillow`. The skills folder is the bundled read-only copy: for a real build copy `roblox-vfx` to a workspace folder first and work there. Then `python sim/serve.py` and open the printed address; the three worked examples (Crimson Detonation, Eclipse Rend, Riptide Lance) should play. Long steps exceed the 300 s command cap: start them in pieces.

## The authoring route (do the steps in order; skipping one is how it comes out "not amazing")
1. REFERENCES FIRST: a real still per move (`work/ref/`, a `refs.json`), gate with `python scripts/ref_board.py refs.json`. For an original effect storyboard it first (`references/DESIGN.md`). Then a phase timeline with numbers (durations, growth curve, hex per phase, layers with the Roblox technique), using the category skeleton in `references/corpus/CATEGORIES.md`. Never author a big effect from imagination.
2. Textures from measured recipes (`sim/tex/make_textures.py`, `vfxtex.py`): hard ~1 px edge plus a separate halo, 2-3 cel grey levels with a darker rim, asymmetric shapes, 4-11% padding. Magic circles: `magic_circles.py`.
3. Meshes in Blender (`sim/mesh/make_meshes.py`, `make_props.py`): U along the motion, V across, full 0..1 UV. Roblox has NO mesh UV scroll: move meshes by Size / CFrame / Transparency tweens.
4. Build as a parametric builder (`sim/effects/build_*.py`), scaled from one size parameter, layer roles: flash, core, body, secondary strokes, ground, residue, screen grade. Register in `sim/effects/index.json`.
5. Judge in the sim: ONE numbered strip at the phase times plus `metrics()`; `python scripts/critic_gate.py sim/effects/<x>.json`. Fix, re-strip.
6. Studio: `node sim/studio_kit.js effects/<e>.json <out>` writes a KIT (`<e>.luau` + `<e>.assets.json`): `buildTemplate(assets, parent)` in EDIT mode (plugin/command bar; game scripts may not write MeshPart.MeshId or SurfaceAppearance.ColorMap) and `spawn` / `play` at runtime. Upload textures as Image and meshes as Model (FBX from `sim/mesh/obj_to_fbx.py`, never raw .obj; Open Cloud key from the env var named in `LOCAL.md`), then read each inserted model's inner MeshId. Before Studio run `seq_check.py` and the Lune `compile_check.luau` / `build_check.luau`.

## Self-review before showing anything
Every layer born from a point and tapered; peak in the first ~25% of life; layers die at different times; flash 1-4 frames then hard off; a dark copy under every bright stroke; white at the peak, colour at the rims; one dominant hue + a desaturated accent; residue outlives the event; greyscale still reads; nothing symmetric; no linear fades. Big moves get camera + a 1-frame flash + held whiteout + cooling ColorCorrection; ordinary moves do not.

## Hard rules
- NEVER draw 3 or 4 curled/hooked arms round a centre (pinwheel, triskelion) in any texture, sigil, rune or swirl: it reads as a swastika, a moderation risk. Use one spiral, concentric rings or straight wedges.
- Roblox has no custom shaders. Glass refracts only on PC/console at good graphics and particles behind glass VANISH: give any hidden lens a non-glass fallback.
- Where to look (router): hits on characters `references/character_effects.md`; target that reacts to hits `references/HitSystem.luau`; memorable moment `references/BEATS.md`; pro layering numbers `references/os_pack_study.md`; category timings `references/corpus/CATEGORIES.md` and `STATS.md`; objects in effects `sim/mesh/make_props.py`; magic and swords `sim/effects/fxmore.py`; R6 poses `fxlib.py`.
- Harvest route (`scripts/offline/harvest_files.py`, `os_to_sim.py`, `scripts/find_vfx.py`) is for placeholders; recipes stay in your own library.
- The large measured corpus (`STATS.json`) is not bundled here; the markdown summaries are.
