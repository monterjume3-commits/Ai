# สิ่งที่รวมเข้ามาในโปรเจกต์นี้

| ที่อยู่ไฟล์ | ที่มา | ขนาด |
|---|---|---|
| `data/roblox-api/api-index.min.json` | ย่อจาก roblox-full-api-dumps (ล่าสุด 1 เวอร์ชัน) | ~0.9 MB |
| `scripts/roblox/usi/` | UltimateSaveInstance (prepass.luau, saveinstance.luau, src/) | ~0.3 MB |

## ฟีเจอร์ที่เพิ่ม

### 1) tool `lookup_roblox_api` (ให้ AI ค้น API แบบออฟไลน์)
- โค้ดอยู่ที่ `src/roblox_api.rs` ฝังไฟล์ index เข้าไบนารีด้วย `include_str!`
- ลงทะเบียนใน `src/tools.rs` (นิยาม tool, ป้ายสถานะ, dispatch) และบอก AI ใน system prompt (`src/ai.rs`)
- ตัวอย่างการเรียก
  - `{"query":"Humanoid"}` ภาพรวม class และ member ของ class นั้น
  - `{"class_name":"Part","query":"Anchored"}` ค้น member รวมที่สืบทอดมา
  - `{"query":"Enum.Material"}` รายการค่าของ enum
  - `{"query":"TweenSize"}` ค้นชื่อทั่ว API
- มี unit test 5 ตัวในไฟล์เดียวกัน (`cargo test roblox_api`)

### 2) ปุ่ม SaveInstance ใน Script Store
- `web/src/components/ScriptStorePanel.tsx` เพิ่มปุ่ม **SaveInstance** ข้างปุ่ม "เพิ่มสคริปต์"
- กดแล้วเปิดฟอร์มสคริปต์ใหม่พร้อมโค้ดเทมเพลต USI ให้ตรวจ/แก้ก่อนกดบันทึก
- ตัวสคริปต์ยังรันผ่าน executor ของผู้ใช้เอง โดยโหลดจาก GitHub ต้นฉบับ (สำเนาในโฟลเดอร์ `scripts/roblox/usi/` ไว้อ้างอิงหรือโฮสต์เอง)

## ตัดออกเพื่อลดขนาด
- `full-dumps/` ทั้ง 33 เวอร์ชัน (~270 MB) และ `reflectionservice-dumps/`
- workflow ของ repo dump (ใช้ ROBLOSECURITY cookie และ secrets) ไม่ได้นำมา

## ยังไม่ได้ทดสอบ
โค้ดใหม่ยังไม่เคยถูกคอมไพล์ ให้รันก่อนอัป:
```
cargo test roblox_api
cargo build --release
cd web && npm run check
```

## ข้อควรรู้
- USI ใช้ได้กับเกมของตัวเองหรือเกมที่ได้รับอนุญาตเท่านั้น และการใช้ executor อาจผิดกฎของ Roblox
- เครดิต USI: phoriah, RealSlimShady2000, centerepic, lua.expert

### 3) Skills + terminal (this build)
- 9 more skills condensed from roblox-ai-skills (`skills/default/`), 22 in total, seeded once under `default_skills_seeded_v5`
- `skill-scripts/` bundles the original scripts; `src/skill_scripts.rs` extracts them and `src/terminal.rs` exports `RYZEX_SKILLS_DIR` to every `run_command`
- Terminal chats now expose `use_skill` / `list_skills` and get the on-demand skill catalogue in the system prompt

Not compiled here (no Rust toolchain in the sandbox): run `cargo test` and `cargo build --release` before shipping.
