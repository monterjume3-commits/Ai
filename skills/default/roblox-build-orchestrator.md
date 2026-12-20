# Roblox build orchestrator (timed, logged build runs)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev). Triggers: "รันบิลด์เกม", "orchestrate build", "ledger", "fan-out", "ทำเกมแบบมีบันทึก". Needs TERMINAL mode + Python 3._

Runs a Roblox game build end to end under a wall-clock cap with a ledger of stalls, fallbacks and interventions. Scripts: `$RYZEX_SKILLS_DIR/roblox-build-orchestrator/` (`scripts/run_log.py`, `references/stage-briefs.md`, `references/write-boundary.md`, worker definitions in `agents/`). Full original: `read_file` on its `SKILL.md`.

HONEST LIMIT FOR THIS APP: the original fans the asset block out to Claude Code subagents (`~/.claude/agents/`). This app has no subagents, so here use SOLO mode (`--mode solo`): one thread runs every stage in order, and the ledger still works. Use the worker briefs in `agents/` as checklists for each asset stage. Do not claim parallel workers ran.

## Every run
1. Start the ledger in the workspace: `python "$RYZEX_SKILLS_DIR/roblox-build-orchestrator/scripts/run_log.py" init --run <name> --mode solo`
2. Run the pipeline in order, bracketing each stage and logging every event as it happens (stalls, fallbacks, each time the user had to intervene). Stage briefs: `references/stage-briefs.md`.
3. Check: `run_log.py decide` then `run_log.py debts`. `decide` reports from measured data whether a split would have paid off; it does not choose for you.

## Rules that decide the architecture
- Only independent, generation-heavy stages are candidates for fan-out (the asset block: map, meshes, UI, animation, VFX, SFX). The dependency-heavy spine (research, design, integration, assembly, playtest, publish) stays on ONE thread.
- Write boundary: only one thread ever touches Roblox Studio (the DataModel is single shared mutable state; a build has lost a day to this twice). See `references/write-boundary.md`.
- An untested orchestration layer is a second variable: if a run goes badly you cannot tell whether the model failed or the briefing did. Rehearse roster changes on a practice run.
- Logging is not optional: a run with no ledger gives no evidence to improve the next one.

## Ending a run
Close the ledger, list open debts (unresolved fallbacks, manual interventions), and tell the user plainly which stages were skipped or degraded and why.
