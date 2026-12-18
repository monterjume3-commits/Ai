# Ryzex DEX AI บน Termux (Android)

คู่มือนี้ใช้รัน Backend + Web UI ในเครื่อง Android โดยไม่ต้องติดตั้ง APK
เมื่อเริ่มเซิร์ฟเวอร์แล้ว ให้เปิด Chrome หรือเบราว์เซอร์ที่ `http://127.0.0.1:18840/`

## 1. เตรียม Termux

แนะนำให้ติดตั้ง Termux รุ่นปัจจุบันจาก F-Droid หรือ GitHub ของ Termux แล้วเปิดแอปและรัน:

```bash
pkg update && pkg upgrade -y
pkg install -y rust nodejs-lts git clang make pkg-config
```

ตรวจสอบเวอร์ชัน:

```bash
rustc --version
cargo --version
node --version
npm --version
```

## 2. ดาวน์โหลดซอร์สโค้ด

```bash
git clone https://github.com/monterjume3-commits/Ai
cd Ai
```

หากเคยดาวน์โหลดไว้แล้ว ให้เข้าโฟลเดอร์โปรเจกต์และอัปเดตด้วย `git pull`

## 3. Build Web UI และ Rust Backend

```bash
cd web
npm ci
npm run build
cd ..
cargo build --release --bin ryzex-dex-ai -j1
```

`-j1` ลดการใช้ RAM ระหว่างคอมไพล์ เหมาะกับมือถือ หากมี RAM เพียงพอสามารถเปลี่ยนเป็น `-j2` ได้
การ build ครั้งแรกอาจใช้เวลานานและต้องมีพื้นที่ว่างเพียงพอสำหรับ Rust toolchain และไฟล์ build

## 4. เริ่มใช้งาน

จากโฟลเดอร์หลักของโปรเจกต์:

```bash
termux-wake-lock
./target/release/ryzex-dex-ai --headless-port 18840
```

เปิดเบราว์เซอร์ไปที่:

```text
http://127.0.0.1:18840/
```

หยุดเซิร์ฟเวอร์ด้วย `Ctrl + C` แล้วปลดล็อก wakelock:

```bash
termux-wake-unlock
```

## 5. เริ่มใช้งานครั้งถัดไป

ไม่ต้อง build ซ้ำทุกครั้ง:

```bash
cd ~/Ai
termux-wake-lock
./target/release/ryzex-dex-ai --headless-port 18840
```

## 6. ข้อจำกัดและการแก้ปัญหา

- ปิด Battery optimization ของ Termux ใน Android Settings เพื่อป้องกันระบบปิดโปรเซสเบื้องหลัง
- อย่าปิด Termux หากต้องการให้เซิร์ฟเวอร์ทำงานต่อ แต่สามารถสลับไปแอปอื่นได้
- หากพอร์ต 18840 ถูกใช้งาน ให้หยุดโปรเซสเดิมก่อน หรือเลือกพอร์ตอื่น เช่น `--headless-port 18841`
- หาก `npm ci` ล้มเหลว ให้ตรวจสอบการเชื่อมต่ออินเทอร์เน็ตและลอง `npm ci` อีกครั้ง
- หาก Cargo build ใช้ RAM มาก ให้ใช้ `-j1` และปิดแอปอื่นก่อน
- Termux ใช้โหมด headless ไม่ได้เปิด Android overlay bubble ของ APK
- ไม่มี OpenCode CLI mode บน Termux ตามข้อจำกัดของแพ็กเกจนี้ ให้เลือก AI Provider แบบ HTTP/API ในหน้า Settings
- Backend bind ที่ `127.0.0.1` เท่านั้น จึงเข้าถึงจากอุปกรณ์เดียวกันเป็นหลัก ไม่ได้เปิดให้เครื่องอื่นในเครือข่ายเข้าถึง

## 7. ข้อมูลและความปลอดภัย

ฐานข้อมูล SQLite และการตั้งค่าจะเก็บใน:

```text
~/.local/share/ryzex-dex-ai
```

เก็บ API key ไว้ในหน้า Settings ของแอปเท่านั้น อย่าแชร์ไฟล์ฐานข้อมูลหรือภาพหน้าจอที่มีข้อมูลลับ
