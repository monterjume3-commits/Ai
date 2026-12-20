# Roblox game ideas from today's market (live scans)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev). Triggers: "ไอเดียเกม", "ควรทำเกมอะไรดี", "เกมอะไรกำลังมา", "trend Roblox", "what should I build". Needs TERMINAL mode + Python 3 + internet (Roblox public APIs, no key)._

Gives UP-TO-DATE game suggestions likely to perform, pulled from the market as it is TODAY. Scripts: `$RYZEX_SKILLS_DIR/roblox-game-ideas/scripts/` (PowerShell `$env:RYZEX_SKILLS_DIR`). Always set `PYTHONUTF8=1` (the terminal already does). Full original with report template: `read_file` on `$RYZEX_SKILLS_DIR/roblox-game-ideas/SKILL.md` and `references/house_rules.md` (read the house rules in full before step 2).

Keep run data OUTSIDE the read-only bundle: use a workspace folder such as `ideas-runs/<YYYY-MM-DD>` and pass it to `--out`. A fresh install has no earlier snapshot: the first run says so and later runs show movers.

## Non-negotiables
1. Every number is pulled in this run. Never quote a player count from memory or an earlier run except as "was X on <date>" beside today's number.
2. Emerging only: pitch INFANCY or early GROWTH niches. MATURITY / DECLINE go under "traps", however big.
3. Deep read before pitching: every shortlisted niche had 6+ queries, a 3-page scan and every matching row read; state how many rows were read (a niche pitched from 14 of 148 rows was dead).
4. Copy the genre, not the game: a new game in a rising format with a twist the format lacks, never a re-skin of the leader.
5. Fewer good ideas beat a full list. If none score VIABLE or better say "nothing worth building came out of today's market" and show the closest.
6. Honest scores (see the game-feasibility skill): a stranger's pitch, no evidence no credit, score what ships. Content value (a video, a post) never counts.

## Steps
0. Context (2 min): ask what the user can build (solo/team, art ability, scope) and any genre they want.
1. Trend scan (~3 min): `python .../roblox-game-ideas/scripts/trend_scan.py --out <run>/trends --rotrends 25`. Read ALL of `trends.md`. Look for young games with big player counts (under 60 days, 1,000+), now/peak near 1 (rising; under 0.4 = past it), genre charts where young games hold 30%+ of players (open) vs under 10% (owned), movers 30%+, several young games sharing one format (early = good, 20+ copies = trap). If it prints WARNING re-run.
1b. Off-platform leads: `steam_scan.py` (Steam breakouts, with a Roblox port check) plus an optional social check.
1c. Memes of the last 1-3 days: `meme_scan.py`, check which Roblox games already use each.
2. Group into candidate niches (judgement). 2b. Breakout combinations (loop + fantasy, untried scan).
3. Deep scan + life cycle for the top 5-6 niches, ONE AT A TIME: `roblox-market-research/scripts/market_scan.py` then `lifecycle.py`.
4. Design one idea per surviving niche.
5. Feasibility on each: `game-feasibility/scripts/score.py` and `success_profile.py` (full rubric, compact report).
6. Report in chat and `<run>/report.md`: ideas with score/verdict/stage/forecast, breakout combinations, near misses, traps right now, what changed since the last run, off-platform leads, fresh memes, and a "Limits" section (pull times, queries/pages/rows read, what was not checked).
