# Roblox liveops & game health (launch measured, fix what the numbers say)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev). Triggers: "เกมฉันเป็นยังไงบ้าง", "ผู้เล่นหนีเร็ว", "retention", "funnel", "launch checklist"._

## Measure the launch (build into the game)
- **Onboarding funnel** with `AnalyticsService:LogOnboardingFunnelStepEvent` (numbered steps: joined, moved, first action, first reward, first upgrade, second session prompt). Every step needs a REAL call site - search the code to prove it exists; a funnel step that never fires is a lie in the dashboard.
- **Progression funnel** for later milestones; **economy events** (`LogEconomyEvent`) for every source/sink of currency.
- **Pacing wall check.** Simulate or hand-calc the time to each purchase/level. If the time between rewards jumps (typical wall around minute 10) players leave; smooth it.
- **Contextual tutorials:** teach each system ONCE, at the moment it is first needed (a prompt when the first upgrade is affordable), never a wall of text at join.
- **Shop gate:** see roblox-purchases (odds shown, first purchase makes sense in session 1, no pay-to-win in competitive modes).
- **Feedback box:** a small in-game form (rate-limited, text-filtered) that stores notes so players can tell you what broke.
- **Tune loop:** change ONE thing, note it with a date, compare before/after the same metric.

## Rating bands (Roblox experiences; use Creator Hub's own benchmarks once 100+ DAU)
| Metric | poor below | ok | good | great |
|---|---|---|---|---|
| Day-1 retention | 8% | 8-12% | 12-18% | 18%+ (platform median ~10%) |
| Day-7 retention | 1% | 1-2% | 2-4% | 4%+ (median ~1.6%) |
| Day-30 retention | 0.3% | 0.3-0.6% | 0.6-1.5% | 1.5%+ (median ~0.5%) |
| Avg session (min) | 7 | 7-10 | 10-15 | 15+ (median ~9.8) |
| Playtime/player/day (min) | 10 | 10-20 | 20-40 | 40+ |
| Payer conversion (daily % of DAU) | 0.3% | 0.3-1% | 1-2% | 2%+ |
| ARPDAU (Robux) | 0.3 | 0.3-1 | 1-3 | 3+ |
| Home play-through rate | 1% | 1-2.5% | 2.5-4% | 4%+ (a floor estimate) |
Priority when fixing: play-through rate and first-play bounce, then D1, then playtime/session, then D7/D30, then monetisation. Retention outranks monetisation. A sample too small to rate is "too early", not a good score.

## Diagnose
- **High bounce (leave in seconds):** slow load, stalls on low-end phones, nothing happens in the first 10 s, confusing start. Fix: lighter first scene, instant core action, guaranteed early win.
- **Low D1:** no reason to return - add a daily goal/offline growth introduced in session 1.
- **Short sessions:** no mid-session goals; add a visible next target every 1-2 minutes.
- **Good retention, no money:** first purchase not natural yet, or shop buried.
- **Players quit at one point:** funnel step drop-off or a pacing wall at that minute.
Ask for numbers from Creator Hub (Analytics) when the user can give them; never invent figures. Public counters (`games.roblox.com/v1/games?universeIds=`) give playing/visits only, not retention. Verify claims about the funnel by reading the actual code paths with tools.
