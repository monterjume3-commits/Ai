//! ชุดเครื่องมือเชลล์ที่ฝังมากับแอปบน Android (ไม่ต้องพึ่ง Termux)
//!
//! หลักการ: CI คอมไพล์ busybox แบบ static แล้วใส่ใน APK เป็น `libbusybox.so`
//! (Android ยอมให้รันไฟล์ใน nativeLibraryDir แม้ targetSdk 34 เหมือนกับ `libllama_server.so`)
//! ตอนเริ่มใช้งานเราสร้าง symlink ชื่อคำสั่ง (ls, grep, sed, tar, vi ...) ใน `<data>/usr/bin`
//! ชี้ไปที่ไฟล์นั้น แล้วตั้ง PATH ให้เทอร์มินัลเห็นโฟลเดอร์นี้ก่อน `/system/bin`
//!
//! เพิ่มโปรแกรมใหม่ในอนาคต: ให้ CI ใส่ `lib<ชื่อ>.so` ใน jniLibs แล้วเพิ่มชื่อใน `EXTRA_BINARIES`

use std::os::unix::fs::symlink;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const BUSYBOX_LIB: &str = "libbusybox.so";

/// โปรแกรมเดี่ยวอื่นที่ฝังเป็น `lib<ชื่อ>.so` (เช่น git แบบ static ในอนาคต)
/// รูปแบบ: (ชื่อคำสั่งที่ผู้ใช้พิมพ์, ชื่อไฟล์ใน nativeLibraryDir)
pub const EXTRA_BINARIES: &[(&str, &str)] = &[];

pub struct Toolbox {
    pub busybox: PathBuf,
    pub prefix: PathBuf,
    pub bin: PathBuf,
    pub home: PathBuf,
    pub tmp: PathBuf,
}

static READY: OnceLock<Option<Toolbox>> = OnceLock::new();

fn native_lib_dir() -> Option<PathBuf> {
    std::env::var("RYZEX_NATIVE_LIB_DIR").ok().map(PathBuf::from)
}

/// เตรียมชุดเครื่องมือ (ทำครั้งเดียวต่อโปรเซส) คืน None ถ้าแอปไม่มี busybox ฝังมา
pub fn ensure(data_dir: &Path) -> Option<&'static Toolbox> {
    READY.get_or_init(|| setup(data_dir)).as_ref()
}

fn setup(data_dir: &Path) -> Option<Toolbox> {
    let lib_dir = native_lib_dir()?;
    let busybox = lib_dir.join(BUSYBOX_LIB);
    if !busybox.is_file() {
        return None;
    }
    let prefix = data_dir.join("usr");
    let bin = prefix.join("bin");
    let home = data_dir.join("home");
    let tmp = data_dir.join("tmp");
    std::fs::create_dir_all(&bin).ok()?;
    let _ = std::fs::create_dir_all(&home);
    let _ = std::fs::create_dir_all(&tmp);

    // path ของ nativeLibraryDir เปลี่ยนทุกครั้งที่อัปเดตแอป จึงจำไว้ว่า symlink ชี้ไปไหน
    let marker = prefix.join(".toolbox-target");
    let wanted = format!("{}|{}", busybox.display(), lib_dir.display());
    let up_to_date = std::fs::read_to_string(&marker).map(|s| s == wanted).unwrap_or(false)
        && bin.join("sh").exists();
    if !up_to_date {
        relink(&busybox, &lib_dir, &bin)?;
        let _ = std::fs::write(&marker, wanted);
    }

    Some(Toolbox { busybox, prefix, bin, home, tmp })
}

fn relink(busybox: &Path, lib_dir: &Path, bin: &Path) -> Option<()> {
    // ล้าง symlink เก่า
    if let Ok(rd) = std::fs::read_dir(bin) {
        for e in rd.flatten() {
            if e.file_type().map(|t| t.is_symlink()).unwrap_or(false) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    // ถาม busybox ว่ามี applet อะไรบ้าง (ต้องตั้ง argv[0] เป็น "busybox")
    let out = std::process::Command::new(busybox)
        .arg0("busybox")
        .arg("--list")
        .output()
        .ok()?;
    let mut made = 0usize;
    for name in String::from_utf8_lossy(&out.stdout).lines() {
        let name = name.trim();
        if name.is_empty() || name.contains('/') {
            continue;
        }
        if symlink(busybox, bin.join(name)).is_ok() {
            made += 1;
        }
    }
    let _ = symlink(busybox, bin.join("busybox"));
    for (cmd, lib) in EXTRA_BINARIES {
        let target = lib_dir.join(lib);
        if target.is_file() {
            let _ = std::fs::remove_file(bin.join(cmd));
            let _ = symlink(&target, bin.join(cmd));
        }
    }
    (made > 0).then_some(())
}

/// ตั้งตัวแปรสภาพแวดล้อมให้โปรเซสลูก (PATH/HOME/TMPDIR/TERM ...)
pub fn apply_env(cmd: &mut tokio::process::Command, tb: &Toolbox) {
    let old = std::env::var("PATH").unwrap_or_else(|_| "/system/bin:/system/xbin".into());
    cmd.env("PATH", format!("{}:{}", tb.bin.display(), old))
        .env("HOME", &tb.home)
        .env("TMPDIR", &tb.tmp)
        .env("PREFIX", &tb.prefix)
        .env("TERM", "xterm-256color")
        .env("LANG", "C.UTF-8");
}
