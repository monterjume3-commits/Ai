# Roblox purchases & monetisation (grant exactly once)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev)._

A receipt handler fails two ways, both costly and silent: it **grants twice** or it **takes Robux and grants nothing**.

## ProcessReceipt rules (one server Script, assigned at top level before anything yields)
A place with no callback auto-acknowledges receipts and an acknowledged receipt can never be fetched again.
1. Player not in this server -> `Enum.ProductPurchaseDecision.NotProcessedYet` (redelivered on join).
2. WAIT for the profile (up to ~30 s while the player stays). Pending receipts arrive on JOIN, usually before data loads; there is no time-based retry, so giving up instantly strands the purchase.
3. No profile -> `NotProcessedYet`.
4. `PurchaseId` already in the profile's ledger -> do not grant; go to step 6.
5. Grant, then record the PurchaseId in the SAME profile with no yield between. Missing handler / handler throws / returns false -> `NotProcessedYet` and record nothing.
6. Save NOW under the session lock (see roblox-datastores).
7. Return `PurchaseGranted` ONLY if that save landed; otherwise `NotProcessedYet`.
Keep the newest ~100 PurchaseIds per profile (cap by count, never by age; old receipts can still return).

## Config
All product ids and game-pass ids in one Config table; log placeholder `0` ids and duplicates at boot. Game pass ids are NOT asset ids. Check pass ownership with `MarketplaceService:UserOwnsGamePassAsync` (pcall + cache per player), and handle `PromptGamePassPurchaseFinished` for live grants.

## Shop gate (before launch)
- No cash-grab packs without value ladders; show odds for every random reward (egg/crate tables) and keep the shown odds equal to the real ones.
- Never gate the core loop behind payment before the player has had a win; first purchase prompt only when the player actually wants the thing (just failed a hard section, just hit a cap).
- Never prompt from the client without a server-side re-check of what the player is buying.
- Player-written text another player sees (pet names, signs) MUST go through `TextService:FilterStringAsync` / TextChatService filtering, fail CLOSED (show nothing if the filter errors). Unfiltered text gets games removed.

## Simulator economy math (sanity)
Use geometric price growth (`price = base * growth^level`, growth ~1.07-1.15), income per second as the pacing driver, rebirth multipliers that make the next loop ~3-10x faster, big numbers formatted with suffixes (K, M, B...) and stored as doubles sanitized for NaN/inf. Test the pace on paper: time to the next purchase should grow gently, not jump (the "minute-10 wall" is where players quit).

## Audit
After writing a handler, re-read it against rules 1-7 line by line. If Studio's `rbx-process-receipt-misuse` skill is available to the user, tell them to run it.
