# Game feasibility audit (brutally honest, scored /100)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev). Triggers: "ไอเดียเกมนี้รอดไหม", "ให้คะแนนไอเดีย", "audit my game idea", "will this perform"._

Job: find every reason a Roblox game idea would NOT perform. A friendly audit is worse than none: a bad idea costs weeks of building. Say the verdict first and plainly ("This is a bad idea as it stands" is a full sentence).

## Anti-bias rules
1. Content value is not the game. Score the game alone.
2. Score it as a stranger's pitch to the DevForum.
3. No evidence, no credit: a dimension with no evidence scores 3 or lower; 6+ needs a cited item (use `web_search`/`web_fetch`, see roblox-market-research).
4. Score what WOULD SHIP, not what could be added. "We could add a daily reward" = no daily reward (it goes in the changes list).
5. Score every dimension BEFORE adding. Never adjust after seeing the total. Add the numbers exactly.
6. Base rate first: most Roblox games get almost no players; copies of a hit mostly fail.
7. "Nobody has done this" is not evidence against. Judge a new combination on its parents (proven loop + proven fantasy), the fit, and whether it is untried.

## Steps
1. Pin the idea in 3-6 lines: core verb, fantasy, a session from join to leave, solo/multi, the hit it riffs on. If something is missing, DON'T ask: audit the most likely version, say what you assumed.
2. Name its kind: copy/re-skin, twist, or combination (loop from one niche + fantasy from another; native / decorative / clash).
3. Gather live market evidence (roblox-market-research). Never numbers from memory.
4. Write the first-2-minutes script (10 s / 30 s / 60 s / 2 min) and score that script.
5. Score the ten dimensions, apply caps, add, give the verdict, list changes that raise the score.

## Ten dimensions (max)
1. **Demand (10)** proven audience? 2 = no game of this type holds 100+ players; 5 = a few at 500-2,000; 8 = one at 10,000+ and still growing.
2. **Room (12)** can a newcomer get any of it? 2 = 5+ copies and none at 1,000, or a direct competitor already does this at scale; 5 = a few copies at 100-1,000 and your twist is something they lack; 8 = no direct competitor, copies did OK, twist clear in one line.
3. **First 2 minutes (15)** biggest weight. 2 = tutorial/lobby wait/rules before anything happens; 5 = core action within 30 s but first win depends on skill or another player; 8 = core action within 10 s, a guaranteed visible win inside 60 s, nothing to learn first. CAP if no early win or if it needs prior skill most players lack.
4. **Day-2 hook (12)** 2 = nothing changes while away; 5 = daily reward exists but hidden; 8 = offline growth or daily goal introduced in session 1 with a plain "come back tomorrow". CAP if no return hook at all.
5. **Cold start (10)** expect single-digit concurrent players for weeks. 2 = needs 2+ humans; 5 = solo works but lesser; 8 = fully fun alone, bots fill seats instantly. CAP if it can't be played without other humans and has no bots.
6. **Depth (10)** minutes 10-30. 2 = one gimmick used up in minutes; 5 = repeatable round + some progression; 8 = varied rounds + progression + social reason.
7. **Scope (8)** 2 = needs lots of content or unproven tech; 5 = one hard system (netcode, physics, AI opponent); 8 = small core, proven tooling, content added after launch.
8. **Discovery (8)** would a player click? 2 = takes a sentence to explain; 5 = clear title, generic image; 8 = title + one image explain it instantly and the first minute delivers (one clear verb, bright, almost no text, every claim true in game).
9. **Monetisation (7)** 2 = nothing natural to sell or pay-to-win; 5 = cosmetics/pass fit but no early reason to buy; 8 = cheap first purchase that makes sense in session 1 + price ladder.
10. **Risk (8)** check the REAL rules (Community Standards, maturity questionnaire, odds disclosure for paid randomness, IP/trademarks). 2 = breaks a rule or needs 18+ or depends on others' IP; 5 = fixable concern; 8 = nothing found after checking. CAP if the core breaks a rule.

Caps: when a cap triggers, the total cannot exceed the cap value you state; name the cap and why.

## Verdict bands
85+ STRONG (rare) | 70-84 GOOD (fix the low dimensions first) | 55-69 VIABLE WITH RISKS (only with the changes) | 40-54 WEAK (don't build as is) | under 40 BAD (fails the basics).

## Report format
Verdict + score first. Then: a table of the ten scores with one evidence line each, the 10/30/60/120-second script, the fatal flaws, and a "changes that raise the score" list with the new forecast. If the game is already live, replace forecasts with measured numbers (roblox-liveops-health): a measured D1 under 8% means Day-2 hook is 3 or lower, whatever the design says.
