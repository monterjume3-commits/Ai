# Create a Roblox game end to end (research, plan, build, playtest, publish)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev). Triggers: "ทำเกม Roblox ให้ครบ", "สร้างเกมตั้งแต่ต้น", "genre → publish", "build a whole game". Needs TERMINAL mode + Python 3; Rojo/Blender/Studio MCP for later stages._

One prompt in, a built and assembled game out. This skill owns research, design and assembly and delegates every asset stage to the skill that proves it. Scripts: `$RYZEX_SKILLS_DIR/create-roblox-game/scripts/` (PowerShell `$env:RYZEX_SKILLS_DIR`). Full original (1,600+ lines, many hard-won rules): `read_file` with `max_chars` on its `SKILL.md`; stage rules in `references/pipeline.md`, `recovery.md`, `publish-checklist.md`, `game-plan.md`, `mcp.md`, `lessons_from_a_launch.md`. Do NOT use Kaggle for any stage (its terms ban it). Work in a workspace folder for the game, never inside the bundled folder.

## Two modes
- DEFAULT: the user's go-ahead is a one-shot request. Run all six sections in order with no approval stop between them, pass each gate, keep `HANDOFF.md` current so a compacted context can resume, and ask only real blockers: credentials, creating the universe/place, publishing.
- SECTION MODE (when the user asks "one section at a time" or their usage limit will not carry the pipeline): do ONE section per session. `python scripts/section.py brief "research and plan"` starts a new game; `section.py resume --game "<words>" --expect <section>` finds an existing game and prints `HANDOFF.md`, scope, exit gate and rules (read `HANDOFF.md` in full first); finish with `section.py close N`, stop, ask for approval, then `section.py approve N --dir <game>` and tell the user it is safe to clear the chat. Never start the next section in the same session.

## The pipeline
```
0 preflight   what is available today, checked live   (scripts/preflight.py)
1 research    research the genre, argue, cite what was read
2 design      design/game.json = THE CONTRACT; 2a game plan (23 sections answered or declined); 2b asset plan per entity
3 code        roblox-code skill: scaffold + check.py gates (scripts/new_game.py, validate.py)
4 map  5 meshes  6 ui  7 animation  8 vfx  9 sfx   (the asset block, mutually independent)
9b integrate  ONE thread: every seam the asset plan named (scripts/verify_wired.py)
10 assembly   ONE thread, Studio, rojo serve
11 playtest   a human
12 publish    Open Cloud (scripts/push_place.py, references/publish-checklist.md)
```
Asset stages map to skills: map (roblox-map-design), meshes (roblox-3d-model), ui (roblox-ui), animation (roblox-animation-runtime), vfx (roblox-vfx), sfx (roblox-sfx), code (roblox-code-craft). Load each with `use_skill` when you reach it.

## Rules that make a run finish
- The run does not stop until the game is complete. Every stage runs; `skip` is not an ending, say plainly what was degraded.
- The LOOP is played before the ART is built (an ordering rule, not a scope rule): prototype one core loop, no shop, no datastore. A generated asset that nothing uses is a failed stage.
- The contract (`game.json`) is the whole design: code and assets are built against it. The game plan and the asset plan come BEFORE the code and the assets.
- Plan the assets before building any; judge an asset in the context it ships in; verify every generated asset in the engine, not only in its own tool.
- Studio work goes through the Studio MCP (no screen takeover). The map and its art live in the place: what edit mode shows is the game. A screenshot can be a stale frame: prove it is fresh.
- PLAY IT. Edit-mode gates do not know whether the game works. Nothing ships untested: the test matrix is the gate.
- Tools you write during a run belong to the skill, not the project. Verify against the real constraint, not an easy proxy. The run has a token budget and images spend it repeatedly: keep images in workers or small.
- Going PUBLIC (real players): before stage 12 run the roblox-liveops-health skill's launch measures (funnels, pacing, feedback mailbox, StoreNames guard so a test place can never touch live saves), then `references/publish-checklist.md` (content-rating questionnaire, text filtering, paid-random odds, no in-game links; verdict READY / NOT READY) and publish to the TEST place first.

## Never delegate
Design judgement (stages 0-2b), the seams between stages (9b), and anything that touches Studio or credentials. Never ask the user to paste secrets into chat.

## In this app
Terminal mode has no Studio bridge tools; Studio-touching steps need the user's Studio MCP. Be explicit about which steps you ran and which are left for the user.
