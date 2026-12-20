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
set_cfg EXTRA_CFLAGS '"-DANDROID -D__ANDROID__ -DSK_RELEASE -fno-short-enums -Wno-error -Wno-implicit-function-declaration -Wno-incompatible-function-pointer-types -Wno-int-conversion"'
# bionic รุ่นใหม่มี adjtimex/getsid/sethostname/strchrnul อยู่แล้ว แต่ busybox มีของตัวเอง (libbb/missing_syscalls.c)
# ปล่อยให้ตัวลิงก์ใช้ตัวแรกที่เจอ แทนที่จะฟ้อง duplicate symbol
set_cfg EXTRA_LDFLAGS '"-static -Wl,--allow-multiple-definition"'
set_cfg STATIC y
# defconfig ของ upstream ปิดเชลล์ (ash) และ date/df/kill ไว้ — เปิดกลับมา ไม่งั้น `busybox sh -c` ใช้ไม่ได้
for k in ASH ASH_ALIAS ASH_GETOPTS ASH_ECHO ASH_PRINTF ASH_TEST ASH_CMDCMD ASH_BASH_COMPAT \
         ASH_RANDOM_SUPPORT ASH_EXPAND_PRMT FEATURE_SH_IS_ASH DATE DF KILL KILLALL PGREP PKILL; do
  set_cfg "$k" y
done
sed -i '/^CONFIG_FEATURE_SH_IS_NONE=y/d' .config
echo "# CONFIG_FEATURE_SH_IS_NONE is not set" >> .config
# ฟีเจอร์ที่ bionic ไม่มี/ไม่จำเป็น
# tc (traffic control) ใช้ macro ของ kernel header ที่ bionic ไม่มี (networking/tc.c ไม่ผ่านการคอมไพล์)
for k in SELINUX FEATURE_UTMP FEATURE_WTMP TC FEATURE_TC_INGRESS; do
  sed -i "/^CONFIG_$k=/d;/^# CONFIG_$k is not set/d" .config
  echo "# CONFIG_$k is not set" >> .config
done
set +o pipefail
yes "" | make oldconfig HOSTCC=gcc >/dev/null
set -o pipefail

if ! make -k -j"$(nproc)" HOSTCC=gcc CC="$CC" AR="$BIN/llvm-ar" NM="$BIN/llvm-nm" \
  STRIP="$BIN/llvm-strip" LD="$BIN/ld.lld" ARCH=arm64 busybox >"$work/make.log" 2>&1; then
  tail -n 60 "$work/make.log"
  # ข้อความสั้นๆ ให้ขึ้นในหน้าสรุปของ run (ไม่ต้องเปิด log)
  # make -k ทำต่อหลังเจอ error จึงรวมไฟล์ที่พังทั้งหมดได้ในรอบเดียว
  files="$(grep -E 'error:' "$work/make.log" | sed 's/:[0-9]*:[0-9]*:.*//' | sort -u | tr '\n' ' ')"
  first="$(grep -E 'error:|undefined reference|fatal error|No such file' "$work/make.log" | head -n 4 | tr '\n' ' ' | tr -d '\r')"
  summary="$(printf 'FILES: %s | %s' "$files" "$first" | cut -c1-1500)"
  echo "::error title=busybox build failed::${summary:-see log}"
  exit 1
fi

"$BIN/llvm-strip" busybox
mkdir -p "$OUT"
cp busybox "$OUT/libbusybox.so"
file "$OUT/libbusybox.so" || true
ls -l "$OUT/libbusybox.so"
