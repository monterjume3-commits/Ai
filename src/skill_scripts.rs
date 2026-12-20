//! สคริปต์ต้นฉบับของ roblox-ai-skills (SyphoDev) ที่ฝังในไบนารี แล้วแตกไฟล์ไปไว้ในโฟลเดอร์ข้อมูลของแอป
//! เพื่อให้โหมดเทอร์มินัลรันได้จริง (`python "$RYZEX_SKILLS_DIR/roblox-code/scripts/check.py" ...`).
//!
//! - แตกไฟล์ครั้งเดียวต่อการรันแอป และข้ามถ้าเนื้อหาบันเดิลไม่เปลี่ยน (เทียบตราประทับ sha256)
//! - เขียนทับเฉพาะไฟล์ที่อยู่ในบันเดิล ไฟล์อื่น (เช่น `LOCAL.md` ที่ผู้ใช้สร้างเอง) ไม่ถูกแตะ
//! - ใบอนุญาตของ SyphoDev (`LICENSE.txt`, `THIRD_PARTY_NOTICES.txt`) อยู่ในบันเดิลด้วย

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(rust_embed::RustEmbed)]
#[folder = "skill-scripts/"]
struct Bundle;

/// ชื่อตัวแปรสภาพแวดล้อมที่ส่งให้ทุกคำสั่งในโหมดเทอร์มินัล
pub const ENV_NAME: &str = "RYZEX_SKILLS_DIR";

const STAMP_FILE: &str = ".bundle-stamp";

static EXTRACTED: OnceLock<Result<PathBuf, String>> = OnceLock::new();

pub fn dir_path(data_dir: &Path) -> PathBuf {
    data_dir.join("skill-scripts")
}

fn bundle_stamp() -> String {
    use std::fmt::Write as _;
    let mut names: Vec<String> = Bundle::iter().map(|n| n.to_string()).collect();
    names.sort();
    let mut acc = String::new();
    for n in &names {
        if let Some(f) = Bundle::get(n) {
            let _ = write!(acc, "{n}:{};", hex::encode(f.metadata.sha256_hash()));
        }
    }
    // ตราประทับย่อ: แฮชรวมแบบ FNV-1a 64 บิต พอสำหรับเช็คว่าเปลี่ยนหรือไม่
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in acc.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{}:{:016x}", names.len(), h)
}

fn extract_into(dest: &Path) -> Result<(), String> {
    let stamp = bundle_stamp();
    let stamp_path = dest.join(STAMP_FILE);
    if std::fs::read_to_string(&stamp_path).map(|s| s.trim() == stamp).unwrap_or(false) {
        return Ok(());
    }
    std::fs::create_dir_all(dest).map_err(|e| format!("สร้างโฟลเดอร์ไม่ได้: {e}"))?;
    for name in Bundle::iter() {
        let rel: &str = &name;
        // กัน path traversal เผื่อบันเดิลถูกแก้ผิด
        if rel.split('/').any(|p| p == ".." || p.is_empty()) {
            continue;
        }
        let Some(file) = Bundle::get(rel) else { continue };
        let target = dest.join(rel);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&target, file.data.as_ref()).map_err(|e| format!("{}: {e}", target.display()))?;
    }
    std::fs::write(&stamp_path, stamp).map_err(|e| format!("เขียนตราประทับไม่ได้: {e}"))?;
    Ok(())
}

/// แตกบันเดิลถ้ายังไม่ได้แตก แล้วคืน path โฟลเดอร์สคริปต์ (Err = แตกไม่สำเร็จ แต่ยังได้ path ไว้แสดง)
pub fn ensure(data_dir: &Path) -> Result<PathBuf, String> {
    EXTRACTED
        .get_or_init(|| {
            let dest = dir_path(data_dir);
            extract_into(&dest).map(|_| dest)
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_has_key_scripts_and_licence() {
        for p in [
            "LICENSE.txt",
            "THIRD_PARTY_NOTICES.txt",
            "roblox-code/scripts/check.py",
            "roblox-ui/scripts/ui_build.py",
            "roblox-vfx/scripts/find_vfx.py",
            "roblox-3d-model/scripts/verify.py",
            "create-roblox-game/scripts/preflight.py",
        ] {
            assert!(Bundle::get(p).is_some(), "missing {p}");
        }
    }

    #[test]
    fn extract_is_idempotent_and_keeps_user_files() {
        let dir = std::env::temp_dir().join(format!("ryzex-skills-{}", uuid::Uuid::new_v4()));
        extract_into(&dir).unwrap();
        assert!(dir.join("roblox-code/scripts/check.py").is_file());
        let local = dir.join("roblox-code/LOCAL.md");
        std::fs::write(&local, "mine").unwrap();
        extract_into(&dir).unwrap(); // ตราประทับตรง -> ไม่เขียนซ้ำ
        assert_eq!(std::fs::read_to_string(&local).unwrap(), "mine");
        // ลบตราประทับเพื่อบังคับแตกใหม่ ไฟล์ผู้ใช้ต้องยังอยู่
        std::fs::remove_file(dir.join(STAMP_FILE)).unwrap();
        extract_into(&dir).unwrap();
        assert_eq!(std::fs::read_to_string(&local).unwrap(), "mine");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
