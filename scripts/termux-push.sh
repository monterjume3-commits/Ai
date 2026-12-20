#!/data/data/com.termux/files/usr/bin/bash
# =====================================================================
#  termux-push.sh — อัปเดตโปรเจกต์ขึ้น GitHub (สาขา web-tools) จาก Termux ทุกขั้นตอนในไฟล์เดียว
#
#  วิธีใช้:
#    bash termux-push.sh                       # หา Ai-web-tools*.zip ในโฟลเดอร์ Download เอง
#    bash termux-push.sh /path/to/file.zip     # ระบุไฟล์ zip
#    bash termux-push.sh /path/to/project-dir  # ระบุโฟลเดอร์โปรเจกต์ (ที่มี Cargo.toml)
#
#  ตัวเลือก:
#    (ค่าเริ่มต้น)       ตรวจแบบเร็ว: tsc --noEmit + cargo check (ไม่สร้างไบนารี)
#    --full              ตรวจเต็ม: build เว็บ + cargo test + cargo build --release (ช้ามากบนมือถือ)
#    --no-build          ข้ามการตรวจทั้งหมด push ทันที
#    -m "ข้อความ commit"  ตั้งข้อความ commit
#    JOBS=2 (ตัวแปร)     จำนวนงานคอมไพล์พร้อมกัน ลดถ้า Termux โดน Killed (ค่าเริ่มต้น 2)
#
#  ตัวแปรที่ตั้งล่วงหน้าได้ (ไม่ตั้งสคริปต์จะถามให้):
#    GITHUB_TOKEN   Personal Access Token ของ GitHub (สิทธิ์ repo) — ไม่ถูกเก็บลงไฟล์ใดๆ
#    GIT_NAME / GIT_EMAIL   ชื่อ/อีเมลสำหรับ commit
# =====================================================================
set -euo pipefail

REPO_URL="${REPO_URL:-https://github.com/monterjume3-commits/Ai.git}"
BRANCH="${BRANCH:-web-tools}"
WORK="${WORK:-$HOME/ai-push-work}"      # โฟลเดอร์ทำงาน (แตก zip + clone)
DO_BUILD=1
FULL=0
export CARGO_BUILD_JOBS="${JOBS:-2}"
MSG="terminal: โหมดประหยัด AI (ปุ่มสลับ AI/ไม่ใช้ AI, !คำสั่ง, ความจำคำสั่ง)"
SRC=""

step() { printf '\n\033[1;36m==> %s\033[0m\n' "$*"; }
warn() { printf '\033[1;33m!! %s\033[0m\n' "$*" >&2; }
die()  { printf '\033[1;31mXX %s\033[0m\n' "$*" >&2; exit 1; }

while [ $# -gt 0 ]; do
  case "$1" in
    --no-build) DO_BUILD=0 ;;
    --full) FULL=1 ;;
    -m) shift; MSG="${1:-$MSG}" ;;
    -h|--help) sed -n '2,24p' "$0"; exit 0 ;;
    *) SRC="$1" ;;
  esac
  shift
done

# ---------------------------------------------------------------- 1) เครื่องมือ
step "1/8 ติดตั้งเครื่องมือที่จำเป็น"
if command -v pkg >/dev/null 2>&1; then
  PKGS="git unzip tar"
  [ "$DO_BUILD" = 1 ] && PKGS="$PKGS nodejs rust python"
  # shellcheck disable=SC2086
  pkg install -y $PKGS >/dev/null
else
  warn "ไม่ใช่ Termux (ไม่มีคำสั่ง pkg) — ข้ามการติดตั้ง ต้องมี git unzip tar พร้อมแล้ว"
fi
for c in git tar; do command -v "$c" >/dev/null 2>&1 || die "ไม่พบคำสั่ง $c"; done

# กันเครื่องหลับระหว่างคอมไพล์ (ถ้ามี termux-api/wake-lock)
if command -v termux-wake-lock >/dev/null 2>&1; then
  termux-wake-lock || true
  trap 'termux-wake-unlock >/dev/null 2>&1 || true' EXIT
fi

# ---------------------------------------------------------------- 2) หาโปรเจกต์
step "2/8 หาไฟล์โปรเจกต์"
mkdir -p "$WORK"
PROJ=""

if [ -z "$SRC" ]; then
  # ไม่ได้ระบุ: ถ้าอยู่ในโฟลเดอร์โปรเจกต์แล้วใช้เลย ไม่งั้นหา zip ล่าสุดใน Download
  if [ -f ./Cargo.toml ] && [ -d ./web ]; then
    SRC="$PWD"
  else
    for d in "$HOME/storage/downloads" "$HOME/storage/shared/Download" "/sdcard/Download" "$HOME/Download" "$PWD"; do
      [ -d "$d" ] || continue
      f="$(ls -t "$d"/Ai-web-tools*.zip 2>/dev/null | head -n1 || true)"
      if [ -n "$f" ]; then SRC="$f"; break; fi
    done
    if [ -z "$SRC" ] && [ ! -d "$HOME/storage" ] && command -v termux-setup-storage >/dev/null 2>&1; then
      warn "ยังไม่ได้ให้สิทธิ์อ่านไฟล์ในเครื่อง รัน: termux-setup-storage (กดอนุญาต) แล้วรันสคริปต์ใหม่"
    fi
  fi
fi
[ -n "$SRC" ] || die "ไม่พบ zip/โฟลเดอร์โปรเจกต์ — ระบุเอง เช่น: bash termux-push.sh ~/storage/downloads/Ai-web-tools-terminal-lite.zip"

if [ -d "$SRC" ]; then
  PROJ="$(cd "$SRC" && pwd)"
elif [ -f "$SRC" ]; then
  rm -rf "$WORK/unzipped"; mkdir -p "$WORK/unzipped"
  unzip -q -o "$SRC" -d "$WORK/unzipped"
  CARGO="$(find "$WORK/unzipped" -maxdepth 3 -name Cargo.toml -not -path '*/node_modules/*' | head -n1 || true)"
  [ -n "$CARGO" ] || die "ใน zip ไม่มี Cargo.toml — ไม่ใช่โปรเจกต์ที่ถูกต้อง"
  PROJ="$(dirname "$CARGO")"
else
  die "ไม่พบ: $SRC"
fi
[ -f "$PROJ/Cargo.toml" ] || die "โฟลเดอร์ $PROJ ไม่มี Cargo.toml"
echo "โปรเจกต์: $PROJ"

# ---------------------------------------------------------------- 3) ตรวจ build
if [ "$DO_BUILD" = 1 ] && [ "$FULL" = 1 ]; then
  step "3/8 ตรวจเต็ม: build เว็บ + test + build --release (ช้ามาก)"
  ( cd "$PROJ/web" && npm install --no-audit --no-fund && npm run build )
  ( cd "$PROJ" && cargo test --release terminal_tools_are_only_visible_in_terminal_chats && cargo build --release )
elif [ "$DO_BUILD" = 1 ]; then
  step "3/8 ตรวจแบบเร็ว: tsc + cargo check (ใช้ $CARGO_BUILD_JOBS งานพร้อมกัน; ครั้งแรกโหลดไลบรารีนาน)"
  ( cd "$PROJ/web" && npm install --no-audit --no-fund && npm run check )
  ( cd "$PROJ" && cargo check )
else
  step "3/8 ข้ามขั้นตรวจ build (--no-build)"
fi

# ---------------------------------------------------------------- 4) ตั้งค่า git
step "4/8 ตั้งค่า git"
if [ -z "$(git config --global user.name || true)" ]; then
  NAME="${GIT_NAME:-}"; [ -n "$NAME" ] || read -r -p "ชื่อสำหรับ commit: " NAME
  git config --global user.name "$NAME"
fi
if [ -z "$(git config --global user.email || true)" ]; then
  EMAIL="${GIT_EMAIL:-}"; [ -n "$EMAIL" ] || read -r -p "อีเมลสำหรับ commit: " EMAIL
  git config --global user.email "$EMAIL"
fi

# โทเคน GitHub (ใช้ผ่าน GIT_ASKPASS ชั่วคราว ไม่ฝังใน URL ไม่เก็บลงไฟล์ถาวร)
ASKPASS=""
cleanup() { [ -n "$ASKPASS" ] && rm -f "$ASKPASS"; return 0; }
trap cleanup EXIT
case "$REPO_URL" in
  https://github.com/*)
    TOKEN="${GITHUB_TOKEN:-}"
    if [ -z "$TOKEN" ]; then
      echo "ต้องใช้ GitHub Personal Access Token (สร้างที่ github.com → Settings → Developer settings → Tokens, ติ๊กสิทธิ์ repo)"
      read -r -s -p "วางโทเคน (พิมพ์แล้วไม่แสดง): " TOKEN; echo
    fi
    [ -n "$TOKEN" ] || die "ไม่มีโทเคน"
    ASKPASS="$(mktemp "$WORK/askpass.XXXXXX")"
    printf '#!/bin/sh\ncase "$1" in\n  *sername*) echo "x-access-token" ;;\n  *) echo "%s" ;;\nesac\n' "$TOKEN" > "$ASKPASS"
    chmod 700 "$ASKPASS"
    export GIT_ASKPASS="$ASKPASS" GIT_TERMINAL_PROMPT=0
    ;;
esac

# ---------------------------------------------------------------- 5) clone สาขาเดิม
step "5/8 ดึง repo ล่าสุด ($BRANCH)"
REPO_DIR="$WORK/repo"
rm -rf "$REPO_DIR"
if git ls-remote --exit-code --heads "$REPO_URL" "$BRANCH" >/dev/null 2>&1; then
  git clone --quiet --branch "$BRANCH" "$REPO_URL" "$REPO_DIR"
else
  warn "ยังไม่มีสาขา $BRANCH บน GitHub — จะสร้างใหม่"
  git clone --quiet "$REPO_URL" "$REPO_DIR"
  git -C "$REPO_DIR" checkout -b "$BRANCH"
fi

# ---------------------------------------------------------------- 6) คัดลอกไฟล์
step "6/8 คัดลอกไฟล์โปรเจกต์เข้า repo (ไม่ลบไฟล์ที่มีอยู่แล้วใน repo)"
( cd "$PROJ" && tar \
    --exclude='./.git' --exclude='./target' --exclude='./dist' \
    --exclude='./web/node_modules' --exclude='./web/dist' \
    --exclude='*.db' --exclude='*.db-wal' --exclude='*.db-shm' --exclude='.env' --exclude='.env.*' \
    -cf - . ) | tar -xf - -C "$REPO_DIR"

# ---------------------------------------------------------------- 7) commit
step "7/8 commit"
cd "$REPO_DIR"
git add -A
if git diff --cached --quiet; then
  echo "ไม่มีอะไรเปลี่ยนจากบน GitHub — ไม่ต้อง push"
  exit 0
fi
git --no-pager diff --cached --stat | tail -n 15
git commit --quiet -m "$MSG"

# ---------------------------------------------------------------- 8) push
step "8/8 push ขึ้น origin/$BRANCH"
if ! git push -u origin "$BRANCH"; then
  die "push ไม่สำเร็จ — ตรวจโทเคน (ต้องมีสิทธิ์ repo) หรือมีคนแก้สาขานี้ก่อน (ให้รันสคริปต์ใหม่เพื่อดึงล่าสุด)"
fi

printf '\n\033[1;32m✓ เสร็จแล้ว\033[0m  https://github.com/monterjume3-commits/Ai/tree/%s\n' "$BRANCH"
