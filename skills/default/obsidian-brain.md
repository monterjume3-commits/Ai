# Obsidian Brain (persistent memory in a Markdown vault)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev). Triggers: "จำไว้ข้ามเซสชัน", "vault", "obsidian", "load/sync/search memory". Needs TERMINAL mode (read_file, write_file, list_dir)._

An AI session starts empty. This gives it a cheap cold start through a small structured vault of plain Markdown (Obsidian is optional, it only makes browsing nice). Rules: minimal context (state note + the task's bundle only), ONE canonical note per topic (update, never duplicate), compressed state (the state note stays under about 300 tokens, old rows are removed), high signal only (decisions, status changes, problems, useful resources; never chit-chat).

Original rule files are on disk under `$RYZEX_SKILLS_DIR/obsidian-brain/`: `rules/load.md`, `rules/sync.md`, `rules/search.md`, `rules/schema.md`, `rules/write-ops.md`, plus `starter-vault/`. `read_file` the matching one before running that mode.

Vault path: ask the user (or read their `LOCAL.md`, copy from `LOCAL.template.md`). No vault yet: copy `starter-vault/` to where they want it, file by file.

## LOAD (session start, when vault context is needed)
1. Read `70 State/Current State.md`; if its `updated` date is over a day old, tell the user it is stale and suggest a sync.
2. Read the last 10 lines of `CHANGELOG.md` and the last 5 lines of `90 Capture/Raw/session-markers.md`.
3. Load only the bundle for the task: a specific project = `registry.yaml` filtered to that id + the project note; debugging = `70 State/Known Problems.md`; entity lookup or research = filter `registry.yaml` by type/summary keyword + top 1-2 notes by `memory_value`; general chat = nothing more.
4. Keep the picture internally; do not print a briefing unless asked. Missing files in steps 1-2 mean a new vault: carry on, SYNC creates them.

## SYNC (after a confirmed decision, status change or new fact worth keeping)
Only for committed changes at high memory_value. Never sync brainstorming, speculation or exploration. Update the existing canonical note, the registry row, the state note and append one line to `CHANGELOG.md`. Write as the `AGENT_NAME` from `LOCAL.md` (default "Claude Code") in `last_agent` and in every change-log line.

## SEARCH
Search `registry.yaml` summaries first, then open only the top notes. Say plainly when nothing is found.
