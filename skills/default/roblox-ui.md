# Roblox UI, headless (HUD, shop, inventory, settings from a JSON spec)
_Adapted from SyphoDev's roblox-ai-skills (free licence, https://www.youtube.com/@SyphoDev). Triggers: "UI", "GUI", "HUD", "ร้านค้า", "หน้าจอเมนู", "ไอคอน", "mockup UI". Needs TERMINAL mode (run_command) + Python 3 + Pillow._

Scripts live in `$RYZEX_SKILLS_DIR/roblox-ui/` (PowerShell: `$env:RYZEX_SKILLS_DIR`). Full original guide: `read_file` on `$RYZEX_SKILLS_DIR/roblox-ui/SKILL.md`. Design numbers (sizes, spacing, touch targets): `references/ui-recipes.md`. Read it before inventing a value.

## The one idea
One JSON spec resolves to ONE tree; that tree emits a PNG mockup (fast local probe), a Rojo `.model.json` (the deliverable) and a Luau builder (paste-in transport). The preview cannot disagree with what ships on any value. Studio stays ground truth for font metrics and gradient banding.

## Quick start
Copy `examples/coin_hud.json` into the workspace, edit, then:
```
python "$RYZEX_SKILLS_DIR/roblox-ui/scripts/ui_build.py" coin_hud.json --out build
python "$RYZEX_SKILLS_DIR/roblox-ui/scripts/verify_ui.py" coin_hud.json
```
- Theme: `"theme": "default"` uses `references/theme.json`; copy and edit it for your own, set `"theme": "mytheme.json"`.
- A label the code fills at runtime ships as `"<unbound>"` with its longest real values in `"samples"`; the text-fit check measures those. A placeholder must be a string live code can never produce.
- Write a small Python generator (using `scripts/ui_kit.py`) that builds the page dicts; do not hand-edit five JSON files. Typical set: HUD, shop, inventory, quests, settings.
- Output flags: `--png --model --luau`, icons folder `--icons <dir>` (a page builds without icons; missing ones are skipped).

## Things that bite
1. `TextScaled` SHRINKS without limit, it never overflows. Unreadable text is the symptom. `verify_ui.py` `text_fit` fails below 55% of designed size or 11pt.
2. PNG and `.model.json` can agree on every value and still disagree on ARRANGEMENT: wrap each laid-out element so the wrapper is the single layout item (shadow + face as siblings doubles the cells), give every element a `LayoutOrder`, keep decorative Frames out of laid-out faces. Render ONE page in Studio before trusting a set.
3. Small dark text: `textStroke` 0 (a stroke of 4 is a heading value and turns body text to mud).
4. Rotated children are clipped by `ClipsDescendants` now; a rotated PARENT still cannot clip unless it is a `CanvasGroup`.
5. Never replace a directory inside a cloud-synced folder; copy file by file.
6. CLIP text-to-image truncates prompts at 77 tokens silently: framing words go at the HEAD of the prompt.

## Icons
- Generated icons use Cloudflare Workers AI (`gen_icons_cf.py`, needs `CF_ACCOUNT_ID` + `CF_API_TOKEN`, about 70 images/day on the free budget, no seed so a reroll is real). Kaggle is OFF (its terms ban this use). The endpoint takes only `prompt` and `steps`; an NSFW false positive needs a reword, not a retry.
- Pipeline: `gen_icons_cf.py --manifest m.json --out raw` then `icon_cutout.py --in raw --out icons --size 256 --sheet sheet.png` (flood fill from the border, never chroma key), `glyphs.py --out icons` (symbols are DRAWN: close, tick, heart, star, lock, plus, minus, arrow), `upload_icons.py`, `gen_icon_bank.py` (Content properties are stripped from `.model.json`, so each ImageLabel carries an `IconName` and a client controller applies the id), then `verify_icon_wiring.py`.
- LOOK at the icon sheet: image models pluralise small nouns (`extra_objects` check). Uploading publishes assets under the user's account: ask first.

## Gates (run them, iterate on these not on the mockup)
`verify_ui.py` (layout, text fit, touch size, safe area), `verify_gestalt.py` (does the page group as intended), `verify_shown.py` (never-shown elements), `verify_labels.py` (dead labels), `verify_name_contract.py`, `verify_screen_stack.py`, `verify_template_children.py`, `verify_text_fill.py`. Each takes the spec; run with `--help`.

## Also
Responsive: test the worst device (small phone) and gamepad focus; settings page via `settings_page.py` and `references/settings-example.json`; localization notes in `references/localization.md`; 9-slice frames via `nineslice.py`; fonts in `references/fonts` are Fredoka (SIL OFL).
