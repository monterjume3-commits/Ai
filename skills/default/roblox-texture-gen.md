# Roblox texture gen (official Studio MCP: generate_texture, generate_material, upload_image)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev). Triggers: "texture", "เท็กซ์เจอร์", "ทำให้เป็นทอง", "สนิม", "camo", "MaterialVariant"._

Written from the official Roblox Studio MCP tool schemas and NOT yet run end to end. This needs the Roblox Studio MCP tools (`generate_texture`, `generate_material`, `upload_image`, `store_image`, `inspect_instance`, `screen_capture`, `execute_luau`). If this chat has no such tools, say so plainly and stop; do not fabricate results. Terminal mode alone cannot call them.

## Pick the route
| Want | Route | Tool |
|---|---|---|
| Reskin a MeshPart or Model ("make the gun gold") | A | `generate_texture` |
| Tileable surface on ordinary Parts (camo panels, rusty plates, floor) | B | `generate_material` |
| An image you already have on a mesh | C | `upload_image` |

`store_image` is NOT an upload: it only makes an `IMAGEID_<id>` URI for other MCP tools (a style hint). It never yields an `rbxassetid`.

## Steps
0. Call `list_roblox_studios` first: it is the health check and gives `studio_id` for every later call. Nothing returned = Studio closed or MCP not connected: stop and tell the user. Several open: confirm which before changing their game.
1. Pin down style ("brushed gold plate", "battle-worn rust") and target. `inspect_instance` the exact path; the class decides the route. A `SurfaceAppearance` child OVERRIDES `TextureID`, so writing `TextureID` under one changes nothing visible.
2. Prompt rule: describe the SURFACE, never an object, and put framing FIRST: `seamless tiling material swatch, macro surface, flat orthographic, no objects, no scene: <material>`. "weathered castle stone wall" came back as a picture of a castle.
3. Route A `generate_texture(studio_id, instance_path, textPrompt, model="Fast"|"Quality")`: it REPLACES the source in place, so clone the target to `ServerStorage.TextureGenBackup` with `execute_luau` first. Optional `hintImage` from `store_image`.
4. Route B `generate_material(studio_id, baseMaterial, materialDescription, materialId, materialPattern="Regular"|"Organic", async)`: set BOTH on each part, `part.Material = Enum.Material.<BaseMaterial>` and `part.MaterialVariant = "<Name>"`, or the variant does not show. Many at once: `async=true` then `wait_job_finished`.
5. Route C `upload_image` takes http URLs, not paths: serve the folder (`python -m http.server 8765` as a background process), pass `http://localhost:8765/x.png`, then stop the server. It returns `rbxassetid://...`. Uploading publishes an asset under the user's account and goes through moderation: get the user's go-ahead first.
6. THE DECAL TRAP: a Decal id in `TextureID` renders grey with no error. It must be an Image id. If the mesh stays grey after moderation, upload via `roblox-3d-model/scripts/upload_asset.py` (uploads as Image).

## Verify
`screen_capture` and look at a full-size capture before saying done. A successful property write is not proof it rendered (SurfaceAppearance override, UVs, moderation delay all look like "nothing changed"). Do not re-upload while moderation is pending.
Look for a hooked cross: three or four curled arms around a centre (pinwheel, triskelion) reads as a swastika and is a ban risk. Regenerate with "no swirls, no pinwheels".

## Not covered
UV-painted textures from a reference picture (use roblox-3d-model's `paint_texture.py`), moderation handling (relay rejections, never retry blindly), uploading without consent.
