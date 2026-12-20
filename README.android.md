# Ryzex DEX AI สำหรับ Android (APK)

โครงสร้าง: แบ็กเอนด์ Rust (axum + SQLite + AI Agent) คอมไพล์เป็น `libryzex_android.so`
ห่อด้วยแอป Android (Kotlin) ที่แสดงหน้า UI ผ่าน WebView ไปที่ `http://127.0.0.1:<port>/`
และมี Foreground Service ค้างไว้ เพื่อให้ Connector ใน Roblox ยังเรียก bridge ได้ตอนสลับไปเล่นเกม

## วิธี build (แนะนำ: GitHub Actions)

1. อัปโหลดโปรเจกต์ทั้งโฟลเดอร์ขึ้น GitHub
2. ไปที่แท็บ **Actions → Build Android APK → Run workflow**
3. รอจนเสร็จ แล้วโหลดไฟล์ `ryzex-dex-ai-apk` (ข้างในคือ `.apk`) จากหน้า Artifacts

## วิธี build เองบนเครื่อง

ต้องมี: Rust + `rustup target add aarch64-linux-android`, `cargo install cargo-ndk`,
Android NDK (ตั้ง `ANDROID_NDK_HOME`), Node 20, JDK 17, Gradle 8.9 / Android SDK 34

```bash
(cd web && npm ci && npm run build)
cargo ndk -t arm64-v8a -o android/app/src/main/jniLibs build --release --lib
gradle -p android assembleRelease
# ผลลัพธ์: android/app/build/outputs/apk/release/app-release.apk
```

## ข้อจำกัดบน Android

- ไม่มีโหมด OpenCode CLI (ใช้ผู้ให้บริการ AI แบบ HTTP เช่น OpenAI-Compatible, Claude, Gemini, OpenRouter)
- ปุ่มเลือกโฟลเดอร์ในตั้งค่าไม่ทำงาน
- APK เซ็นด้วย debug key เพื่อให้ติดตั้งได้ทันที ถ้าจะเผยแพร่ให้ใช้ keystore ของตัวเอง
- สร้างมาสำหรับ arm64-v8a (มือถือส่วนใหญ่) ถ้าต้องการ 32-bit ให้เพิ่ม `-t armeabi-v7a`

## เทอร์มินัลในแอป (ไม่ต้องใช้ Termux)

CI คอมไพล์ busybox แบบ static (`scripts/android/build-busybox.sh`) แล้วฝังใน APK เป็น `libbusybox.so`
เหมือนกับ `libllama_server.so` (Android ยอมให้รันไฟล์ใน nativeLibraryDir แม้ targetSdk 34)
ตอนรันคำสั่ง แอปจะสร้าง symlink (`ls`, `grep`, `sed`, `awk`, `tar`, `vi` ...) ใน `<data>/usr/bin`
แล้วตั้ง `PATH`, `HOME`, `TMPDIR` ให้ ถ้า APK ไม่มี busybox จะถอยกลับไปใช้ `/system/bin/sh`

เพิ่มโปรแกรมใหม่ในอนาคต: ให้ CI คอมไพล์แบบ static เป็น `lib<ชื่อ>.so` ใส่ใน `jniLibs/arm64-v8a`
แล้วเพิ่มคู่ชื่อใน `EXTRA_BINARIES` ที่ `src/toolbox.rs`

ข้อจำกัด: busybox ไม่มี git/python, `#!/usr/bin/env` ไม่มีบน Android, และ busybox wget อาจรองรับ https ไม่ครบ
busybox เป็น GPLv2 ถ้าแจกจ่าย APK ต้องแนบ/ชี้ซอร์สของ busybox ตามไลเซนส์
