# Set up the Roblox skills on this machine (tool check + per-skill LOCAL.md)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev). Triggers: "ตั้งค่าสกิล", "ติดตั้ง Rojo", "เช็คเครื่องมือ", "setup skills", "ใช้ครั้งแรก". Needs TERMINAL mode._

Everything machine-specific (game folders, Blender path, rig file, VFX library, env var NAMES for keys) lives in one `LOCAL.md` per skill, next to that skill's original guide. Skills read it first. This skill writes those files WITH the user. In this app the scripts are in `$RYZEX_SKILLS_DIR` (PowerShell `$env:RYZEX_SKILLS_DIR`); that bundled folder is replaced when the app updates its bundle but your own `LOCAL.md` files are never overwritten.

## Rules
- Ask, do not assume: offer what you detected as the default and let the user confirm or change.
- NEVER write a secret into a file. Keys live in environment variables; `LOCAL.md` records only the variable NAME. Show the user how to set it themselves and never ask them to paste a key into chat.
- Install nothing without a yes. Explain what a missing tool is for and give the link or command.
- Configure only what they will use. Never set up Kaggle (its terms ban these skills' use).

## Steps
1. Check the machine: `python "$RYZEX_SKILLS_DIR/roblox-skills-setup/scripts/check_setup.py"` and show the table (Python, Rojo, Wally, Lune, Selene, StyLua, Blender, Studio MCP). A missing Studio-MCP line is not an error by itself.
2. Ask which parts they want. Sensible order: Code (Rojo, Wally, Lune, Selene, StyLua via a toolchain manager such as Rokit; check each README for repo names), Roblox Studio MCP (enable in Studio's Assistant/MCP settings), UI/maps/VFX/SFX (Python + Studio), 3D models and animation (Blender 4.x; the generative mesh step uses a Hugging Face Space with `HF_TOKEN`; read `roblox-3d-model/references/licences.md` before using a model), permanent uploads (optional `ROBLOX_API_KEY` with asset upload + `ROBLOX_USER_ID`), cutscenes (Python + Studio), ideas/market research (Python + internet, no key), live stats (own game's universe id and an analytics-read key in an env var), memory (obsidian-brain, nothing to install).
3. Environment variables are set by the user (PowerShell: `setx NAME value`, or the system settings; POSIX: their shell profile). Do not do it for them with a pasted secret.
4. For each skill they chose: copy `LOCAL.template.md` to `LOCAL.md` in that skill's folder, ask the questions, auto-detect what you can (tool paths via `where`/`which`), and write only names and paths.
5. The VFX library (about 250 MB of generated textures and meshes) is built once per machine and lives outside the skill folder; explain this before starting it.
6. Smoke test: run one cheap check per configured skill (`--help` on its main script, `check_setup.py` again) and report pass/fail plainly. Re-run this skill any time to add a skill later.
