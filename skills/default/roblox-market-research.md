# Roblox market research & game ideas (live data only)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev). Triggers: "มีคนทำเกมนี้ยัง", "เกมแนวไหนกำลังมา", "what should I build", "who are the competitors"._

Use `web_fetch` / `web_search` (no shell, no scripts). Every player count, visit count and date must be pulled NOW. Say when it was pulled. Never quote from memory.

## Two mistakes to avoid
- **Judging a niche by its hit.** One game at 40K players proves the audience exists, not that a NEW game gets any of it. The cohort base rate (how games created AFTER the hit did) answers that, and it is usually much worse.
- **Numbers from memory or blogs.** Tracker sites (RoTrends, RoWatcher) only for history the API lacks (peaks, trend lines); they disagree, so say which and when.

## Public endpoints (try with web_fetch; if blocked or empty, fall back to web_search and say so)
- Place -> universe: `https://apis.roblox.com/universes/v1/places/{placeId}/universe`
- Game stats (playing, visits, created, updated, name, description): `https://games.roblox.com/v1/games?universeIds={id1},{id2},...`
- Likes/dislikes: `https://games.roblox.com/v1/games/votes?universeIds={ids}`
- Search: `https://apis.roblox.com/search-api/omni-search?searchQuery={text}` (may need extra params such as a sessionId)
- Charts/sorts: `https://apis.roblox.com/explore-api/v1/get-sorts?sessionId={uuid}`
- History/peak trend: `https://www.rotrends.com/game/{universeId}`
- Off-platform leads: Steam most played, Google Trends daily RSS (`https://trends.google.com/trending/rss?geo=US`).
Be gentle: one request at a time (Roblox rate-limits). If a lookup fails, retry later before using the number.

## Method
1. Write the idea in one line, then name four groups: **Direct** (same concept, any name), **Parent** (the hit it riffs on), **Copies** (others using the parent's formula), **Base genre** (the plain version).
2. Search 4-8 phrasings per group (literal name, synonyms, how a kid would type it, the twist word alone, the parent's name). One query samples one corner of the index.
3. READ THE DESCRIPTIONS, not just names. Flags: "reupload/reset/if this gets taken down" (numbers unreliable), very new + huge visits (trend or paid boost; check visits/day), many near-identical games the same week (a wave of copies = saturation rising), updated long ago but still holding players (durable) vs updated weekly with 0 players (dying).
4. **Life-cycle stage.** Treat a niche like a technology S-curve: INFANCY / early GROWTH can be pitched; MATURITY / DECLINE are traps however big the old numbers (a niche that was a trend a year ago = decline; a former wave of old games with big visits and few players now = past). Confirm the leader's 7-day trend: falling week on week is not emerging.
5. **Cohort rate.** Count games created after the parent and how many reached 100 / 1,000 playing. Split re-skins (same verb, new reward) from mutations (new mechanic) before calling a family saturated.
6. Report: groups, rows read (say how many), stage, cohort rate, the gap.

## "What should I build?" (ideas run)
Look for **young games (under ~60 days) with 1,000+ players**: that format is open to newcomers now. Genre charts where young games hold 30%+ of players let newcomers in; under 10% = owned by old games. Rising/peak ratio near 1 = still climbing; under 0.4 = past it.
Rules: (a) copy the GENRE not the game: a rising format + a twist its games lack; (b) fewer good ideas beat a full list: if nothing scores VIABLE (game-feasibility), say "nothing worth building came out of today's market" and show the closest; (c) emerging niches only; (d) assume a solo/small-team build, a first version in ~2 weeks, all ages, no licensed IP, little ad budget unless the user says otherwise; (e) don't pitch a copy of the user's own live game; (f) run every shortlisted idea through game-feasibility before showing it, and keep any content/video value out of the score. Use `remember` to note ideas already ruled out and why.
