# Roblox 3D models, headless (Blender-first)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev). Triggers: "โมเดล 3D", "mesh", "ปืน", "สัตว์", "ตัวละคร", "อาคาร", "export GLB/FBX". Needs TERMINAL mode + Python 3 + Blender 4.x (set env `BLENDER` or put `blender` on PATH)._

Scripts: `$RYZEX_SKILLS_DIR/roblox-3d-model/scripts/` (PowerShell `$env:RYZEX_SKILLS_DIR`); references in `.../references/`. Full original: `read_file` on `.../roblox-3d-model/SKILL.md` (very long) and `references/traps.md` (the full trap list, read it before a first run). Copy anything you will edit into the workspace; the bundled folder is read-only reference.

## Decide the shape class first. EVERY route is Blender
| Object | Route |
|---|---|
| Creatures/animals from a reference picture | `references/creature-route.md`: built from volumes (`scripts/creature/build_creature.py`, `measure.py`, `view.py`), measured against the reference outline, painted with `paint_texture.py`. Design notes `creature-design.md` |
| A PLAYABLE custom character (mascot with clothes, tail, own walk/run/idle) | `references/playable-character.md` |
| Guns, crates, vehicles, machinery, buildings, furniture (flat faces, hard edges) | code-built in bpy from real components: boxes, cylinders, bevels, booleans; each component its own object with one named material (colour arrives with no paint step). Variants regenerate in one turn |
| Plants, foliage, cloth ("grown" silhouettes) | bpy primitives or curves, voxel remesh into one closed surface, decimate (`grass_clump.py`, `tier3_props.py`, `primitive_fallback.py` are the pattern) |
| Character HAIR | never the generative pipeline (it melts thin locks into a helmet): build locks as curves in Blender |
| Optional sculpted look from a concept image | generative pipeline (Hi3DGen on a Hugging Face Space, 1-2 a day, needs `HF_TOKEN`, `pip install gradio_client`) or Kiln (`references/kiln-route.md`) |

Kaggle is OFF for every stage (its terms ban this use; an account was banned). Do not use `kaggle_*.py`, and never create a second account. Image generation: Cloudflare Workers AI (`CF_ACCOUNT_ID`, `CF_API_TOKEN`) via `concept_image.py` / `gen_concepts_cf.py`.

## Verification is cheap at 2D, expensive at 3D
For any generated look: concept image, then verify it (is it one object, right object, facing the right way) BEFORE any 3D step. Never skip the gate. Everything after it is deterministic: a bad mesh from a good image is a seed problem, rerun.

## Things that bite (details in references/traps.md)
1. A GLB imports as triangle soup (245k vertices welding back to 41k). Weld right after import (clear custom split normals, merge by distance) or decimate under-reduces and Smart UV makes sub-pixel islands that bake a perfectly FLAT normal map, with every step exiting 0. `mesh_pipeline.py` already welds.
2. Hi3DGen gives geometry only: no colour, no UVs. Colour comes from stage 4b `paint_texture.py` (`make_paint_spec.py` writes the spec; examples `references/example-cow.paint.json`).
3. Budget: Roblox hard cap is 20,000 triangles per MeshPart, but aim UNDER 10,000 (mobile). Bake detail into a tangent normal map instead of discarding it. Textures are capped at 1024x1024 for `SurfaceAppearance`: bake at 1024.
4. Upload as `assetType: Model`, never `Mesh` (the wrong one looks like a permissions error). `scripts/upload_asset.py` refuses `Mesh`. Textures upload as Image; a Decal id in `TextureID` renders grey.
5. An open edge is a hole in Roblox (one side drawn): assert a closed mesh before export. A Blender -Y front arrives as local -Z. 1 stud = 0.302 m. Keep collision on unless the object is named walk-through.
6. Two ids per asset (the Model id and the inner MeshId) and they are not interchangeable; `fill_meshbank_ids.py` and `mesh_bank.py` handle the bank.

## Typical build
1. Pick the route above; read its reference.
2. Build (`python scripts/<builder>.py` for creatures; bpy script run as `"$BLENDER" -b -P script.py` for hard surface).
3. Verify: `scripts/verify.py`, `check_prop.py`, `render_check.py`, `verify_texture.py`, `compare_sheet.py` (look at the renders; a passing script is not proof it looks right), `check_colours.py`.
4. Export: `export_for_studio.py` (static), `export_skinned.py` (rigged quadrupeds, `quadruped_rig.py` / `quadruped_anim.py`).
5. Into Studio with no upload: serve blobs to localhost only (`serve_assets.py`) and `references/studio_import.lua`; for permanent assets `upload_asset.py` (needs `ROBLOX_API_KEY` with Assets write, and `ROBLOX_USER_ID` or `ROBLOX_GROUP_ID`). Uploading publishes under the user's account: ask first.
6. Batches: `batch.py` runs a whole set from a spec.

Fallback ladder when a stage fails: retry the seed, then a simpler route, then `primitive_fallback.py`. Say what degraded.
