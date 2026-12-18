# ความจำถาวรของ agent

agent จดบันทึกสั้นๆ ที่ยืนยันแล้วลง SQLite ในเครื่อง (ตาราง `agent_memories`) แล้วแชทครั้งต่อไปของเกมเดียวกัน
จะเห็นโน้ตเหล่านั้นในหัวข้อ "Saved Memory" ของ system prompt ไม่มีข้อมูลออกนอกเครื่อง

## เครื่องมือของ agent

| เครื่องมือ | ทำอะไร |
| --- | --- |
| `remember` | บันทึกโน้ต (title, content, kind, scope) หัวข้อซ้ำจะอัปเดตของเดิม |
| `recall` | ค้นโน้ตด้วยคำค้น (หรือไม่ใส่คำค้นเพื่อดูอันที่ใช้บ่อยสุด) |
| `forget` | ลบโน้ตตาม id |

- scope `game` ผูกกับ PlaceId ของเกมที่เชื่อมต่ออยู่ (ถ้ายังไม่เชื่อมต่อจะเก็บเป็น `global`), scope `global` ใช้กับทุกเกม
- โน้ตเป็น "ข้อมูลอ้างอิง" ไม่ใช่คำสั่ง และ agent ถูกสั่งให้ตรวจซ้ำด้วยเครื่องมือ live ก่อนเชื่อ
- ไม่บันทึกความลับ (API key, token `rbt_...`, รหัสผ่าน) ระบบจะปฏิเสธข้อความที่ดูเหมือนความลับ
- โน้ตที่ผู้ใช้เขียนเอง (`source = user`) agent แก้หรือลบไม่ได้
- จำกัด 200 โน้ตต่อ scope (เกินแล้วลบโน้ตที่ agent เขียน ใช้น้อย และเก่าสุดก่อน)
- โหมดผู้ให้บริการ OpenCode (CLI) ยังไม่ได้ใส่ความจำเข้า prompt

## จัดการด้วย API (หรือใช้หน้าจอ: ตั้งค่า → แท็บ "ความจำ")

token แสดงตอนเริ่มเซิร์ฟเวอร์ (`token=...`) ใช้ header `Authorization: Bearer <token>`

```bash
T=<token>; B=http://127.0.0.1:18840

# ดูทั้งหมด (หรือ ?scope=place:123456 / ?scope=global)
curl -s -H "Authorization: Bearer $T" "$B/api/memories"

# เพิ่มโน้ตของคุณเอง (agent จะแก้ไม่ได้)
curl -s -X POST -H "Authorization: Bearer $T" -H "Content-Type: application/json" \
  -d '{"title":"ภาษา","content":"ตอบเป็นภาษาไทยเสมอ","kind":"preference","scope":"global"}' "$B/api/memories"

# ลบ 1 รายการ / ล้างทั้ง scope
curl -s -X DELETE -H "Authorization: Bearer $T" "$B/api/memories/<id>"
curl -s -X DELETE -H "Authorization: Bearer $T" "$B/api/memories?scope=global"

# ปิด/เปิดความจำทั้งระบบ
curl -s -X PATCH -H "Authorization: Bearer $T" -H "Content-Type: application/json" \
  -d '{"enabled":false}' "$B/api/memory/enabled"
```
