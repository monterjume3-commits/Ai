# Ryzex DEX AI บน Termux (Android)

รันเป็นเซิร์ฟเวอร์ headless ในเครื่อง แล้วเปิด UI ผ่านเบราว์เซอร์มือถือที่ `http://127.0.0.1:18840/`
ข้อมูลทั้งหมดเก็บใน SQLite ที่ `~/.local/share/ryzex-dex-ai` (ใช้ `--data-dir` เพื่อเปลี่ยนที่เก็บได้)

## ติดตั้งและ build

```bash
pkg install rust nodejs clang make git
git clone https://github.com/monterjume3-commits/Ai && cd Ai
(cd web && npm ci && npm run build)
cargo build --release --bin ryzex-dex-ai -j2
```

> ใช้ `--bin ryzex-dex-ai` เพื่อข้ามไลบรารี JNI สำหรับแอป APK (ไม่จำเป็นบน Termux)
> `-j2` ช่วยลดการใช้แรมระหว่างคอมไพล์ ถ้าเครื่องแรมน้อยให้ลองเป็น `-j1`

## รัน

```bash
termux-wake-lock
./target/release/ryzex-dex-ai --headless-port 18840
```

ถ้าไม่ใส่ `--headless-port` บน Android โปรแกรมจะเริ่มโหมดเดียวกันนี้เองโดยใช้พอร์ตจากตั้งค่า (ค่าเริ่มต้น 18840)

## ข้อควรรู้

- ปิด Battery optimization ของ Termux เพื่อไม่ให้ Android หยุดโปรเซสตอนสลับไปเล่นเกม
- ไม่มีโหมด OpenCode CLI บน Termux ให้ใช้ provider แบบ HTTP (OpenAI-compatible, Claude, Gemini, OpenRouter ฯลฯ)
- เซิร์ฟเวอร์ bind ที่ 127.0.0.1 เท่านั้น
