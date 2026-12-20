#!/usr/bin/env bash
# คอมไพล์ busybox แบบ static สำหรับ Android arm64 ด้วย NDK (clang)
# ผลลัพธ์: $1/libbusybox.so  (ไฟล์เดียวที่ฝังใน APK แล้วถูกเรียกผ่าน symlink ชื่อคำสั่ง)
#
# ใช้ configs/android_ndk_defconfig ของ upstream เป็นฐาน (ปิด applet ที่ bionic ไม่รองรับไว้แล้ว)
# แล้วเขียนทับเฉพาะส่วนคอมไพเลอร์/ลิงก์ ซึ่งเดิมตั้งไว้สำหรับ gcc ARM 32-bit รุ่นเก่า
set -euo pipefail

OUT="${1:?usage: build-busybox.sh <output-dir>}"
NDK="${ANDROID_NDK_HOME:?ต้องตั้ง ANDROID_NDK_HOME}"
API="${ANDROID_API:-28}"
TAG="${BUSYBOX_TAG:-1_36_1}"
BIN="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
CC="$BIN/aarch64-linux-android${API}-clang"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
git clone --depth 1 --branch "$TAG" https://git.busybox.net/busybox "$work/src"
cd "$work/src"

cp configs/android_ndk_defconfig .config
set_cfg() { # set_cfg KEY VALUE(with quotes if string)
  sed -i "/^# CONFIG_$1 is not set/d;/^CONFIG_$1=/d" .config
  echo "CONFIG_$1=$2" >> .config
}
set_cfg CROSS_COMPILER_PREFIX '""'
set_cfg SYSROOT '""'
set_cfg EXTRA_CFLAGS '"-DANDROID -D__ANDROID__ -DSK_RELEASE -fno-short-enums -Wno-error"'
set_cfg EXTRA_LDFLAGS '"-static"'
set_cfg STATIC y
# ฟีเจอร์ที่ bionic ไม่มี/ไม่จำเป็น
for k in SELINUX FEATURE_UTMP FEATURE_WTMP; do
  sed -i "/^CONFIG_$k=/d;/^# CONFIG_$k is not set/d" .config
  echo "# CONFIG_$k is not set" >> .config
done
yes "" | make oldconfig HOSTCC=gcc >/dev/null

make -j"$(nproc)" HOSTCC=gcc CC="$CC" AR="$BIN/llvm-ar" NM="$BIN/llvm-nm" \
  STRIP="$BIN/llvm-strip" LD="$BIN/ld.lld" ARCH=arm64 busybox

"$BIN/llvm-strip" busybox
mkdir -p "$OUT"
cp busybox "$OUT/libbusybox.so"
file "$OUT/libbusybox.so" || true
ls -l "$OUT/libbusybox.so"
