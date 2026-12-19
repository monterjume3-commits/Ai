# ดัชนีค้นหาแมพ (Map Index)

เมื่อสแกน DataModel ของ Roblox ผลสแกนจะถูกบันทึกเป็น **ตารางค้นหาใน SQLite** (`map_nodes`, `map_scans`)
นอกเหนือจาก snapshot ก้อนเดิมในแชท เพื่อให้ค้นหาได้ทันทีและไม่ทำงานซ้ำซ้อน

## ทำงานอย่างไร

| ก่อน | หลัง |
|---|---|
| ทุกครั้งที่ AI ค้นหา ต้องโหลดและ parse `snapshot_json` ทั้งก้อน แล้วเดินต้นไม้ทีละ node | ค้นด้วย SQL จากตาราง `map_nodes` (ชื่อ / ClassName / Service / พิกัด) |
| สแกนซ้ำแล้วเขียนทับ JSON ทั้งก้อนเสมอ | เทียบ hash ถ้าแมพเหมือนเดิมจะไม่เขียนซ้ำ ถ้าเปลี่ยนจะอัปเดตเฉพาะ node ที่ต่าง (เพิ่ม/แก้/ลบ) |
| เชื่อมต่อซ้ำ / AI เรียก `trigger_rescan` ซ้ำ → สั่งสแกนซ้ำทุกครั้ง | ข้ามถ้ามีผลสแกนที่ใหม่พอและครอบคลุม depth/nodes ที่ขอ หรือมีสแกนที่กำลังรันอยู่แล้ว |
| แต่ละแชทสแกนแมพเดียวกันแยกกัน | แชทที่เล่นแมพเดียวกัน (PlaceId เดียวกัน) ใช้ข้อมูลร่วมกัน แชทใหม่ได้ snapshot คัดลอกไปเลย |

- แมพถูกระบุด้วย `PlaceId` (ถ้าไม่มีใช้ `GameId` ถ้าไม่มีอีกก็ผูกกับแชทนั้น)
- การสแกนที่ตื้นกว่าเดิม **ไม่ลบ** ข้อมูลลึกที่เคยเก็บไว้ node จะถูกลบก็ต่อเมื่อ parent ของมันถูกสแกนครบแล้วไม่พบมัน
- แชทเก่าที่มี snapshot อยู่แล้วจะถูกสร้างดัชนีให้อัตโนมัติครั้งแรกที่เปิดแอป

## ตั้งค่า

Settings → **อายุผลสแกนที่ใช้ซ้ำได้ (วินาที)** (`scan_cache_ttl_secs`, ค่าเริ่มต้น 300, `0` = สแกนใหม่เสมอ)

## สำหรับ AI

- `trigger_rescan` — ถ้ามีผลสแกนใหม่พอ จะตอบ `cached: true` ทันทีโดยไม่สแกน ใส่ `force: true` เมื่อรู้ว่าแมพเพิ่งเปลี่ยน
- `search_instances`, `inspect_instance`, `get_class_stats`, `find_nearby_instances` — อ่านจากดัชนี (ถ้ายังไม่มีดัชนีจะถอยกลับไปใช้ snapshot แบบเดิม)

## HTTP API

```
GET  /api/chats/{id}/map/search?q=gate&class_name=Part&service=Workspace&limit=40
GET  /api/chats/{id}/map/info
POST /api/chats/{id}/scan      body: { "use_cache": true }   # ใช้ผลเดิมถ้ายังใหม่; ไม่ใส่ = สแกนใหม่
```

ปุ่มสแกนใน UI ยังสแกนใหม่เสมอ แต่ถ้ามีคำสั่งสแกนที่ยังรอผลอยู่จะไม่สั่งซ้ำ

โค้ดอยู่ที่ `src/mapindex.rs`

## เข้าไปอ่านและดาวน์โหลดแมพ

ใน DEX Explorer มีปุ่ม **โหลดแมพ: JSON / CSV / TXT** ที่ส่วนหัว และปุ่มดาวน์โหลดกิ่งที่เลือกในช่อง Properties (เป็น JSON)

```
GET /api/chats/{id}/map/children?path=game.Workspace      # ไล่เปิดอ่านทีละชั้น (path ว่าง = รายการ Service)
GET /api/chats/{id}/map/node?path=game.Workspace.Map      # อ่าน node เดียวแบบเต็ม (properties ทั้งหมด)
GET /api/chats/{id}/map/export?format=json|csv|txt        # ดาวน์โหลดทั้งแมพ
GET /api/chats/{id}/map/export?format=json&path=game.Workspace.Map   # ดาวน์โหลดเฉพาะกิ่งนี้
```

ลิงก์ดาวน์โหลดแนบ session token ผ่าน `?token=` ให้อัตโนมัติ

## ที่เก็บสคริปต์ (Script Store)

เก็บซอร์สโค้ดสคริปต์ของ **เกมที่คุณเปิดแก้ไขใน Roblox Studio เอง** ไว้ในแอป เพื่อเปิดอ่านและดาวน์โหลดภายหลัง

1. ติดตั้ง Studio plugin ของแอป (ลิงก์ใน Settings) และเปิด Allow HTTP Requests
2. กดปุ่ม **Connect DEX AI** แล้วกดปุ่ม **Send Scripts** บนแถบ Plugins — plugin อ่าน `.Source` ของทุก Script / LocalScript / ModuleScript ส่งเข้าแอปเป็นชุดๆ
3. ในแอป DEX Explorer กดปุ่ม **ที่เก็บสคริปต์** เพื่อค้นหา เปิดอ่าน คัดลอก หรือโหลด `.lua` รายตัว / ทั้งหมด (`.lua` รวมไฟล์เดียว หรือ `.json`)

ส่งซ้ำได้: ตัวที่เหมือนเดิมไม่เขียนซ้ำ ตัวที่แก้ไขจะอัปเดต ตัวที่ถูกลบจากเกมจะถูกลบออกจากที่เก็บ

```
GET /api/chats/{id}/scripts?q=...                       # รายการ (ไม่รวมซอร์ส)
GET /api/chats/{id}/scripts/read?path=game.X.Y          # อ่านซอร์ส; เพิ่ม &raw=true เพื่อโหลดเป็น .lua
GET /api/chats/{id}/scripts/export?format=lua|json      # โหลดทั้งที่เก็บ
```

### ที่มาของสคริปต์ และประวัติเวอร์ชัน

ที่เก็บรวมสคริปต์จากสามที่มา ติดป้ายและกรองได้ในหน้าต่าง "ที่เก็บสคริปต์"

| ป้าย | มาจาก |
|---|---|
| Studio | ปุ่ม Send Scripts ใน Studio plugin (พาธขึ้นต้น `game.`) |
| AI เขียน | ปุ่ม **เก็บ** ใต้โค้ด Lua ในแชท (พาธ `ai.<ชื่อ>`) |
| เขียนเอง | ปุ่ม **เพิ่มสคริปต์** วาง/เขียนโค้ดเองในแอป (พาธ `manual.<ชื่อ>`) |

- ทุกครั้งที่เนื้อหาเปลี่ยน จะเก็บเป็นเวอร์ชันใหม่ (สูงสุด 50 เวอร์ชันต่อสคริปต์) เนื้อหาเหมือนเดิมไม่สร้างเวอร์ชันซ้ำ
- กดไอคอนนาฬิกาเพื่อดูประวัติ เปิดอ่านเวอร์ชันเก่า และ **ย้อนกลับเป็นเวอร์ชันนี้** (สร้างเป็นเวอร์ชันใหม่ ไม่ลบประวัติ)
- แก้ไข/ย้อนกลับได้เฉพาะสคริปต์ที่ AI เขียนหรือเขียนเอง; สคริปต์จาก Studio อ่านและโหลดได้อย่างเดียว (ข้อมูลจริงอยู่ในเกมของคุณ)
- การส่ง Send Scripts รอบใหม่ลบเฉพาะสคริปต์ที่มาจาก Studio ที่หายไปจากเกม ไม่แตะสคริปต์ AI / เขียนเอง

```
POST   /api/chats/{id}/scripts   body: { "name": "...", "source": "...", "origin": "ai|manual", "path": "(ถ้าแก้ตัวเดิม)" }
DELETE /api/chats/{id}/scripts?path=ai.Door
GET    /api/chats/{id}/scripts/versions?path=ai.Door
GET    /api/chats/{id}/scripts/read?path=ai.Door&version=2     # &raw=true เพื่อโหลดเป็น .lua
```

หมายเหตุ: ข้อมูลจาก Studio มาจาก Studio plugin เท่านั้น ตัว loader ที่รันผ่าน executor ไม่ดึงซอร์สสคริปต์
