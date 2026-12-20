//! โหมดเทอร์มินัล: เครื่องมือรันคำสั่งเชลล์ + อ่าน/เขียนไฟล์ + ดูโฟลเดอร์
//!
//! เครื่องมือกลุ่มนี้ถูกส่งให้โมเดลและอนุญาตให้รันเฉพาะแชทที่ `chat_mode == "terminal"`
//! เท่านั้น (กรองใน `tools::filter_tools_for_mode` และตรวจซ้ำใน `tools::execute_tool`).

use crate::state::AppState;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::io::AsyncReadExt;
use tokio_util::sync::CancellationToken;

pub const TERMINAL_TOOL_NAMES: &[&str] = &["run_command", "read_file", "write_file", "list_dir"];

/// เครื่องมือชุดย่อยสำหรับโมเดลโลคัลขนาดเล็ก
pub const TERMINAL_LITE_TOOL_NAMES: &[&str] = &["run_command", "read_file", "list_dir"];

/// ชุดเครื่องมือขั้นต่ำของแชทเทอร์มินัล (ประหยัดโทเคน): AI แค่สั่งคำสั่ง/อ่าน/เขียนไฟล์
pub const TERMINAL_MIN_TOOL_NAMES: &[&str] = &["run_command", "read_file", "write_file", "list_dir"];

const DEFAULT_TIMEOUT_SECS: u64 = 60;
const MAX_TIMEOUT_SECS: u64 = 300;
const STDOUT_MAX_CHARS: usize = 10_000;
const STDERR_MAX_CHARS: usize = 5_000;
/// เพดานไบต์ที่เก็บจาก pipe ต่อสตรีม (กันหน่วยความจำบวมเมื่อคำสั่งพ่นเอาต์พุตมหาศาล)
const PIPE_CAP_BYTES: usize = 1024 * 1024;
const READ_MAX_BYTES: u64 = 512 * 1024;
const READ_DEFAULT_CHARS: usize = 12_000;
const WRITE_MAX_BYTES: usize = 1024 * 1024;
const LIST_MAX_ENTRIES: usize = 200;

pub fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "run_command",
                "description": "Run ONE shell command on the user's computer and return stdout, stderr and the exit code. Uses PowerShell on Windows and `sh` elsewhere. Runs in the chat workspace unless `cwd` is given. Non-interactive only: stdin is closed, so never run commands that wait for input. Output is truncated and the command is killed after `timeout_secs`.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "command": { "type": "string", "description": "The shell command line to run" },
                        "cwd": { "type": "string", "description": "Working directory (absolute, or relative to the workspace). Default: the workspace" },
                        "timeout_secs": { "type": "integer", "description": "Kill the command after this many seconds (default 60, max 300)" }
                    },
                    "required": ["command"],
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "read_file",
                "description": "Read a UTF-8 text file (up to ~512 KB is scanned). Relative paths resolve against the workspace. Binary files are rejected.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "File path" },
                        "max_chars": { "type": "integer", "description": "Max characters returned (default 12000, max 40000)" }
                    },
                    "required": ["path"],
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "write_file",
                "description": "Create or overwrite a text file (or append to it). Parent folders are created automatically. Relative paths resolve against the workspace. Max 1 MB per call.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "File path" },
                        "content": { "type": "string", "description": "Full text content to write" },
                        "append": { "type": "boolean", "description": "Append instead of overwrite (default false)" }
                    },
                    "required": ["path", "content"],
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "list_dir",
                "description": "List the files and folders directly inside a directory (not recursive). Default: the workspace.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Directory path (default: the workspace)" }
                    },
                    "additionalProperties": false
                }
            }
        }),
    ]
}

/// โฟลเดอร์ทำงานของแชทเทอร์มินัล: ใช้ workspace ที่ตั้งไว้ (ตั้งค่า → OpenCode)
/// ถ้าไม่ได้ตั้ง/ไม่มีอยู่จริง ใช้โฟลเดอร์ Home ของผู้ใช้
pub fn workspace_dir(state: &AppState) -> PathBuf {
    let configured = state
        .store
        .get_settings()
        .map(|s| s.opencode_workspace)
        .unwrap_or_default();
    let configured = configured.trim();
    if !configured.is_empty() {
        let p = PathBuf::from(configured);
        if p.is_dir() {
            return p;
        }
    }
    // Android: โฟลเดอร์ Home ของโปรเซสมักชี้ไปที่ที่อ่าน/เขียนไม่ได้ (permission denied)
    // จึงใช้โฟลเดอร์ส่วนตัวของแอป (ตรงกับ HOME ของ toolbox) เป็นค่าเริ่มต้น
    if cfg!(target_os = "android") {
        let home = state.data_dir.join("home");
        let _ = std::fs::create_dir_all(&home);
        if home.is_dir() {
            return home;
        }
    }
    dirs::home_dir()
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

fn resolve_path(base: &Path, raw: &str) -> PathBuf {
    let p = PathBuf::from(raw.trim());
    if p.is_absolute() {
        p
    } else {
        base.join(p)
    }
}

pub fn system_prompt(state: &AppState) -> String {
    let ws = workspace_dir(state);
    let shell = if cfg!(windows) {
        "PowerShell"
    } else if cfg!(target_os = "android") {
        "busybox sh (Android; no git/python unless installed; use busybox applets)"
    } else {
        "sh"
    };
    let skills_ref = if cfg!(windows) {
        format!("$env:{}", crate::skill_scripts::ENV_NAME)
    } else {
        format!("\"${}\"", crate::skill_scripts::ENV_NAME)
    };
    let android_note = if cfg!(target_os = "android") {
        "Android: cwd is app-private. Shared storage is /sdcard (needs the user to grant file access); other apps' /data is never accessible. On 'permission denied' tell the user to tap the file-permission button; do not retry.\n"
    } else {
        ""
    };
    // สั้นที่สุดเท่าที่ทำได้: ประหยัดโทเคนทุกเทิร์น
    format!(
        "Terminal agent. OS={os}, shell={shell}, cwd={ws}. Reply in Thai, very briefly.\n\
Call run_command with ONE command per call (non-interactive, use -y/--no-pager). Do not explain before running; the command output is shown to the user automatically, so never repeat it.\n\
Ask first before destructive commands (rm -rf, force push, reset --hard). Never print secrets. The app asks the user to confirm risky commands: if a result says needs_approval or read_only_mode, stop and wait; never retry or work around it.\n\
{android_note}Skill scripts: python {skills_ref}/<skill>/scripts/<name>.py",
        os = std::env::consts::OS,
        shell = shell,
        ws = ws.display(),
        skills_ref = skills_ref,
        android_note = android_note
    )
}

// ───────────────── ด่านความปลอดภัยของคำสั่งที่ AI สั่ง ─────────────────

/// ระดับและเหตุผลที่คำสั่งนี้เสี่ยง (ใช้ในการ์ดยืนยัน) คืน None ถ้าไม่เสี่ยง
pub fn risk_of(command: &str) -> Option<(&'static str, &'static str)> {
    let c = format!(" {} ", command.to_lowercase());
    let any = |ns: &[&str]| ns.iter().any(|n| c.contains(n));
    if c.contains("| sh") || c.contains("| bash") {
        return Some(("สูง", "ดาวน์โหลดสคริปต์จากเน็ตแล้วรันทันที โดยไม่ได้ตรวจเนื้อหา"));
    }
    if any(&[
        " rm -rf", " rm -fr", " rm -r ", "remove-item", " shred ", " mkfs", " dd ", "format-volume",
        " drop table", " drop database", "reset --hard", "push --force", "push -f", "--force-with-lease",
        " git clean",
    ]) {
        return Some(("สูง", "ลบหรือเขียนทับข้อมูลถาวร หรือย้อนประวัติ กู้คืนไม่ได้"));
    }
    if any(&[
        " rm ", " rmdir ", " del ", " erase ", " mv ", " truncate ", "> /", " pkg uninstall",
        " pip uninstall", " npm uninstall",
    ]) {
        return Some(("กลาง", "ลบหรือย้ายไฟล์"));
    }
    if any(&[
        " chmod ", " chown ", "chmod -r", "chown -r", " kill ", " killall ", " pkill ", " shutdown",
        " reboot", "sudo ",
    ]) {
        return Some(("กลาง", "เปลี่ยนสิทธิ์ไฟล์ หรือหยุดโปรเซส/ระบบ"));
    }
    if any(&["curl ", "wget "]) {
        return Some(("ต่ำ", "เชื่อมต่ออินเทอร์เน็ตหรือดาวน์โหลดไฟล์"));
    }
    None
}

/// คำสั่งที่แก้ไขไฟล์/ระบบ (ถูกบล็อกในโหมดอ่านอย่างเดียว)
fn looks_like_write(command: &str) -> bool {
    let c = format!(" {} ", command.to_lowercase());
    matches!(risk_of(command), Some(("สูง", _)) | Some(("กลาง", _)))
        || [" touch ", " mkdir ", " cp ", " tee ", " sed -i", " install ", ">>", " > "]
            .iter()
            .any(|n| c.contains(n))
}

fn terminal_mode(state: &AppState) -> String {
    state
        .store
        .get_settings()
        .map(|s| s.terminal_mode)
        .unwrap_or_else(|_| "ask".into())
}

/// ด่านสำหรับคำสั่งที่ AI สั่งเท่านั้น (คำสั่งที่ผู้ใช้พิมพ์เองไม่ผ่านด่านนี้)
/// คืน Some(ผลปฏิเสธ) ถ้าต้องหยุด — ผู้ใช้กดยืนยันในแชทแล้วคำสั่งจะรันผ่านเส้นทางคำสั่งตรง
pub fn guard_ai_command(state: &AppState, args: &Value) -> Option<(bool, String, Value)> {
    let command = args["command"].as_str().unwrap_or("").trim();
    let mode = terminal_mode(state);
    if mode == "auto" {
        return None;
    }
    if mode == "readonly" && looks_like_write(command) {
        return Some((
            false,
            "โหมดอ่านอย่างเดียว: คำสั่งนี้แก้ไขไฟล์ จึงไม่ถูกรัน (ผู้ใช้สลับโหมดได้ใต้ช่องพิมพ์)".into(),
            json!({
                "ok": false, "error": "read_only_mode", "command": command,
                "note": "ยังไม่ได้รัน เพราะอยู่ในโหมดอ่านอย่างเดียว ใช้คำสั่งที่อ่านอย่างเดียว หรือบอกผู้ใช้ให้สลับโหมด"
            }),
        ));
    }
    if let Some((level, why)) = risk_of(command) {
        if level != "ต่ำ" {
            return Some((
                false,
                format!("🔒 รอยืนยัน (ความเสี่ยง{level}): {why}"),
                json!({
                    "ok": false, "error": "needs_approval", "risk": level, "reason": why, "command": command,
                    "note": "ยังไม่ได้รัน รอผู้ใช้กดยืนยันในแชท ห้ามสั่งซ้ำและห้ามอ้อมด้วยคำสั่งอื่น"
                }),
            ));
        }
    }
    None
}

/// ด่านของ write_file ที่ AI สั่ง: โหมดอ่านอย่างเดียวห้ามเขียน, โหมดถามก่อนห้ามเขียนนอก workspace
pub fn guard_ai_write(state: &AppState, args: &Value) -> Option<(bool, String, Value)> {
    let mode = terminal_mode(state);
    if mode == "auto" {
        return None;
    }
    if mode == "readonly" {
        return Some((
            false,
            "โหมดอ่านอย่างเดียว: ไม่เขียนไฟล์ (ผู้ใช้สลับโหมดได้ใต้ช่องพิมพ์)".into(),
            json!({ "ok": false, "error": "read_only_mode", "note": "ยังไม่ได้เขียนไฟล์" }),
        ));
    }
    let raw = args["path"].as_str().unwrap_or("").trim();
    if raw.is_empty() {
        return None;
    }
    let base = workspace_dir(state);
    let target = resolve_path(&base, raw);
    let escapes = target.components().any(|c| matches!(c, std::path::Component::ParentDir));
    if !target.starts_with(&base) || escapes {
        return Some((
            false,
            "🔒 ไฟล์อยู่นอก workspace จึงไม่เขียนให้ (สลับเป็นโหมดรันเองถ้าต้องการ)".into(),
            json!({ "ok": false, "error": "outside_workspace", "path": target.display().to_string() }),
        ));
    }
    None
}

// ───────────────── ความจำคำสั่ง (ไม่ใช้ AI) ─────────────────
// เก็บ "ข้อความที่ผู้ใช้สั่ง → ลำดับคำสั่งที่รันสำเร็จ" ไว้ในไฟล์ ถ้าสั่งซ้ำจะรันจากความจำทันที ไม่ต้องเรียกโมเดล
// รูปแบบรายการ: { "commands": [{command, cwd}], "msg": <id ข้อความผู้ใช้>, "risky": bool, "at": ts }

const CMD_CACHE_MAX: usize = 200;
const CMD_CACHE_TEXT_MAX: usize = 300;
const POLITE_SUFFIXES: &[&str] = &["นะครับ", "นะคะ", "ครับ", "ค่ะ", "คะ", "หน่อย", "ด้วย", "นะ", " please"];

fn cmd_cache_path(state: &AppState) -> PathBuf {
    state.data_dir.join("terminal_cmds.json")
}

/// ทำให้ข้อความเทียบกันได้: ตัวพิมพ์เล็ก, ตัดช่องว่างเกิน/เครื่องหมายวรรคตอน/คำลงท้ายสุภาพ
fn normalize_request(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .filter(|c| !matches!(c, '?' | '!' | ',' | ';' | ':' | '"' | '\'' | '(' | ')' | '[' | ']' | '{' | '}' | '…' | '。' | '？'))
        .collect();
    let mut t = cleaned.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    loop {
        let before = t.len();
        for suf in POLITE_SUFFIXES {
            if let Some(rest) = t.strip_suffix(suf) {
                if !rest.trim().is_empty() {
                    t = rest.trim_end().to_string();
                }
            }
        }
        if t.len() == before {
            break;
        }
    }
    t
}

/// คำสั่งที่ลบ/เขียนทับ/ย้อนประวัติ: ไม่เก็บไว้รันซ้ำโดยไม่ผ่าน AI (ให้ AI ถามยืนยันทุกครั้ง)
fn is_risky_command(command: &str) -> bool {
    let c = format!(" {} ", command.to_lowercase());
    const NEEDLES: &[&str] = &[
        " rm ", " rmdir ", " del ", " erase ", "remove-item", " mv ", " shred ", " truncate ",
        "reset --hard", "push --force", "push -f", "--force-with-lease", " git clean", " mkfs", " dd ",
        " shutdown", " reboot", " kill ", " killall ", " pkill ", "chmod -r", "chown -r", "format-volume",
        " drop table", " drop database", "> /", "sudo ", " pkg uninstall", " pip uninstall", " npm uninstall",
        "curl ", "wget ",
    ];
    NEEDLES.iter().any(|n| c.contains(n)) || c.contains("| sh") || c.contains("| bash")
}

fn load_cmd_cache(state: &AppState) -> serde_json::Map<String, Value> {
    std::fs::read_to_string(cmd_cache_path(state))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

fn save_cmd_cache(state: &AppState, map: &serde_json::Map<String, Value>) {
    if let Ok(text) = serde_json::to_string_pretty(&Value::Object(map.clone())) {
        let _ = std::fs::write(cmd_cache_path(state), text);
    }
}

/// ลำดับคำสั่งที่จำไว้สำหรับข้อความนี้ (ตรงกันทั้งข้อความหลัง normalize) → [(command, cwd)]
pub fn cached_commands(state: &AppState, text: &str) -> Option<Vec<(String, Option<String>)>> {
    let key = normalize_request(text);
    if key.is_empty() {
        return None;
    }
    let map = load_cmd_cache(state);
    let e = map.get(&key)?;
    if e["risky"].as_bool().unwrap_or(false) {
        return None;
    }
    let list: Vec<(String, Option<String>)> = if let Some(arr) = e["commands"].as_array() {
        arr.iter()
            .filter_map(|c| {
                let command = c["command"].as_str()?.to_string();
                let cwd = c["cwd"].as_str().map(str::to_string).filter(|x| !x.is_empty());
                Some((command, cwd))
            })
            .collect()
    } else if let Some(command) = e["command"].as_str() {
        // รูปแบบเก่า (คำสั่งเดียว)
        let cwd = e["cwd"].as_str().map(str::to_string).filter(|x| !x.is_empty());
        vec![(command.to_string(), cwd)]
    } else {
        Vec::new()
    };
    if list.is_empty() {
        None
    } else {
        Some(list)
    }
}

/// ลบความจำของข้อความนี้ (คืน true ถ้ามีให้ลบ)
pub fn drop_cached(state: &AppState, text: &str) -> bool {
    let key = normalize_request(text);
    let mut map = load_cmd_cache(state);
    let existed = map.remove(&key).is_some();
    if existed {
        save_cmd_cache(state, &map);
    }
    existed
}

/// ลบความจำทั้งหมด (คืนจำนวนที่ลบ)
pub fn forget_all(state: &AppState) -> usize {
    let n = load_cmd_cache(state).len();
    let _ = std::fs::remove_file(cmd_cache_path(state));
    n
}

/// แก้รายการของข้อความผู้ใช้ล่าสุดในแชท; เทิร์นใหม่ (msg id ต่างจากเดิม) เริ่มรายการใหม่
fn update_entry(state: &AppState, chat_id: &str, f: impl FnOnce(&mut Value)) {
    let last_user = state
        .store
        .list_messages(chat_id)
        .unwrap_or_default()
        .into_iter()
        .rev()
        .find(|m| m.role == "user");
    let Some(m) = last_user else { return };
    let text = m.content.trim();
    if text.is_empty() || text.starts_with("$ ") || text.starts_with('!') || text.chars().count() > CMD_CACHE_TEXT_MAX {
        return;
    }
    let key = normalize_request(text);
    if key.is_empty() {
        return;
    }
    let mut map = load_cmd_cache(state);
    let mut entry = match map.get(&key) {
        Some(e) if e["msg"].as_str() == Some(m.id.as_str()) => e.clone(),
        _ => json!({ "commands": [], "msg": m.id, "risky": false }),
    };
    f(&mut entry);
    entry["at"] = json!(chrono::Utc::now().timestamp());
    map.insert(key, entry);
    while map.len() > CMD_CACHE_MAX {
        let oldest = map
            .iter()
            .min_by_key(|(_, v)| v["at"].as_i64().unwrap_or(0))
            .map(|(k, _)| k.clone());
        match oldest {
            Some(k) => {
                map.remove(&k);
            }
            None => break,
        }
    }
    save_cmd_cache(state, &map);
}

/// จำคำสั่งที่ AI รันสำเร็จ ต่อท้ายลำดับของเทิร์นนี้ (คำสั่งเสี่ยงจะทำให้รายการนี้ไม่ถูกรันซ้ำอัตโนมัติ)
pub fn remember_command(state: &AppState, chat_id: &str, args: &Value) {
    let command = args["command"].as_str().unwrap_or("").trim().to_string();
    if command.is_empty() {
        return;
    }
    let cwd = args["cwd"].as_str().unwrap_or("").to_string();
    update_entry(state, chat_id, |e| {
        if is_risky_command(&command) {
            e["risky"] = json!(true);
        } else if let Some(arr) = e["commands"].as_array_mut() {
            arr.push(json!({ "command": command, "cwd": cwd }));
        }
    });
}

/// เทิร์นนี้มีการเขียนไฟล์ ฯลฯ ซึ่งรันซ้ำจากคำสั่งอย่างเดียวไม่ได้ → ไม่ให้รันซ้ำอัตโนมัติ
pub fn mark_unreplayable(state: &AppState, chat_id: &str) {
    update_entry(state, chat_id, |e| {
        e["risky"] = json!(true);
    });
}

/// รายการสกิลแบบ on-demand สำหรับแชทเทอร์มินัล (ต่อท้าย system prompt) เพื่อให้โมเดลรู้ว่ามีสกิลอะไร
/// และเรียก `use_skill` ตามชื่อก่อนลงมือ; สกิลที่เป็น always-active ของโหมด Roblox ไม่ถูกใส่ที่นี่
#[allow(dead_code)]
pub fn skills_catalogue(skills: &[crate::models::SkillRecord]) -> String {
    let list: Vec<&crate::models::SkillRecord> = skills
        .iter()
        .filter(|s| s.enabled && !s.always_active && !s.content.trim().is_empty())
        .collect();
    if list.is_empty() {
        return String::new();
    }
    let mut out = String::from(
        "\n# Available On-Demand Skills\nIf the user's task matches a skill below, call `use_skill` with its exact name BEFORE running commands to load its full instructions. Skills marked Terminal mode name scripts you run with run_command (see the Roblox skill scripts note above).\n",
    );
    for s in list {
        let d = s.description.trim();
        out.push_str(&format!("- {}: {}\n", s.name.trim(), if d.is_empty() { "(no description)" } else { d }));
    }
    out
}

#[cfg(windows)]
fn shell_command(command: &str) -> tokio::process::Command {
    let mut c = tokio::process::Command::new("powershell.exe");
    c.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"]);
    c.arg(format!(
        "$ProgressPreference='SilentlyContinue'; [Console]::OutputEncoding=[System.Text.Encoding]::UTF8; {command}"
    ));
    // CREATE_NO_WINDOW: ไม่เด้งหน้าต่างคอนโซลขึ้นมาจากแอป GUI
    c.creation_flags(0x0800_0000);
    c
}

#[cfg(all(not(windows), not(target_os = "android")))]
fn shell_command(command: &str) -> tokio::process::Command {
    let mut c = tokio::process::Command::new("sh");
    c.arg("-c").arg(command);
    c
}

/// Android: ใช้ busybox ที่ฝังมากับ APK (`libbusybox.so`) เป็นเชลล์ + ชุดคำสั่งพื้นฐาน
/// ถ้าไม่มี busybox (เช่น build เก่า) จะถอยกลับไปใช้ /system/bin/sh ของเครื่อง
#[cfg(target_os = "android")]
fn shell_command_android(command: &str, data_dir: &Path) -> tokio::process::Command {
    if let Some(tb) = crate::toolbox::ensure(data_dir) {
        // ถ้า busybox ตัวนี้ไม่มีเชลล์ (applet sh) ให้ใช้ /system/bin/sh แต่ยังได้ PATH ของ toolbox
        let mut c = if tb.bin.join("sh").exists() {
            let mut c = tokio::process::Command::new(&tb.busybox);
            // busybox เลือก applet จาก argv[0] จึงต้องตั้งเป็น "busybox" (ชื่อไฟล์จริงคือ libbusybox.so)
            c.arg0("busybox").arg("sh").arg("-c").arg(command);
            c
        } else {
            let mut c = tokio::process::Command::new("/system/bin/sh");
            c.arg("-c").arg(command);
            c
        };
        crate::toolbox::apply_env(&mut c, tb);
        return c;
    }
    let mut c = tokio::process::Command::new("sh");
    c.arg("-c").arg(command);
    c
}

async fn read_capped<R: tokio::io::AsyncRead + Unpin>(mut reader: R, cap: usize) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        match reader.read(&mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                // อ่านต่อจนจบเสมอ เพื่อไม่ให้โปรเซสลูกค้างเพราะ pipe เต็ม แต่เก็บแค่ไม่เกิน cap
                if out.len() < cap {
                    let take = n.min(cap - out.len());
                    out.extend_from_slice(&buf[..take]);
                }
            }
        }
    }
    out
}

/// ตัดข้อความยาวโดยเก็บส่วนหัว ~60% และส่วนท้าย ~40% (ข้อผิดพลาดมักอยู่ท้ายเอาต์พุต)
fn clip_middle(s: &str, max: usize) -> (String, bool) {
    let total = s.chars().count();
    if total <= max {
        return (s.to_string(), false);
    }
    let head_n = max * 6 / 10;
    let tail_n = max - head_n;
    let head: String = s.chars().take(head_n).collect();
    let tail: String = s.chars().skip(total - tail_n).collect();
    (
        format!("{head}\n... [ตัดออก {} ตัวอักษร] ...\n{tail}", total - max),
        true,
    )
}

fn fail(summary: impl Into<String>, error: &str) -> (bool, String, Value) {
    (false, summary.into(), json!({ "ok": false, "error": error }))
}

pub async fn run_command(
    state: &AppState,
    args: &Value,
    cancel: CancellationToken,
) -> (bool, String, Value) {
    let command = args["command"].as_str().unwrap_or("").trim().to_string();
    if command.is_empty() {
        return fail("ต้องระบุ command", "missing_command");
    }

    let base = workspace_dir(state);
    let cwd = match args["cwd"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
        Some(c) => resolve_path(&base, c),
        None => base.clone(),
    };
    if !cwd.is_dir() {
        return (
            false,
            format!("ไม่พบโฟลเดอร์ทำงาน: {}", cwd.display()),
            json!({ "ok": false, "error": "cwd_not_found", "cwd": cwd.display().to_string() }),
        );
    }

    let timeout_secs = args["timeout_secs"]
        .as_u64()
        .unwrap_or(DEFAULT_TIMEOUT_SECS)
        .clamp(1, MAX_TIMEOUT_SECS);

    #[cfg(target_os = "android")]
    let mut cmd = shell_command_android(&command, &state.data_dir);
    #[cfg(not(target_os = "android"))]
    let mut cmd = shell_command(&command);
    // เชื่อมสคริปต์ของสกิลเข้ากับเทอร์มินัล: ให้ทุกคำสั่งรู้ตำแหน่งสคริปต์และใช้ UTF-8
    let _ = crate::skill_scripts::ensure(&state.data_dir);
    cmd.env(
        crate::skill_scripts::ENV_NAME,
        crate::skill_scripts::dir_path(&state.data_dir),
    )
    .env("PYTHONUTF8", "1")
    .env("PYTHONIOENCODING", "utf-8");
    cmd.current_dir(&cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let started = Instant::now();
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return (
                false,
                format!("เริ่มรันคำสั่งไม่ได้: {e}"),
                json!({ "ok": false, "error": "spawn_failed", "detail": e.to_string() }),
            );
        }
    };

    let out_task = child
        .stdout
        .take()
        .map(|s| tokio::spawn(read_capped(s, PIPE_CAP_BYTES)));
    let err_task = child
        .stderr
        .take()
        .map(|s| tokio::spawn(read_capped(s, PIPE_CAP_BYTES)));

    let mut timed_out = false;
    let mut cancelled = false;
    let status = tokio::select! {
        r = child.wait() => r.ok(),
        _ = cancel.cancelled() => {
            cancelled = true;
            let _ = child.kill().await;
            None
        }
        _ = tokio::time::sleep(Duration::from_secs(timeout_secs)) => {
            timed_out = true;
            let _ = child.kill().await;
            None
        }
    };

    // ถ้าคำสั่งลูกยังถือ pipe ค้างอยู่ ไม่รอเกิน 2 วินาที
    async fn collect(task: Option<tokio::task::JoinHandle<Vec<u8>>>) -> Vec<u8> {
        match task {
            Some(t) => tokio::time::timeout(Duration::from_secs(2), t)
                .await
                .ok()
                .and_then(|r| r.ok())
                .unwrap_or_default(),
            None => Vec::new(),
        }
    }
    let out_bytes = collect(out_task).await;
    let err_bytes = collect(err_task).await;

    let (stdout, out_clipped) = clip_middle(&String::from_utf8_lossy(&out_bytes), STDOUT_MAX_CHARS);
    let (stderr, err_clipped) = clip_middle(&String::from_utf8_lossy(&err_bytes), STDERR_MAX_CHARS);

    let exit_code = status.and_then(|s| s.code());
    let ok = exit_code == Some(0) && !timed_out && !cancelled;
    let duration_ms = started.elapsed().as_millis() as u64;

    let summary = if timed_out {
        format!("คำสั่งหมดเวลา ({timeout_secs} วินาที) และถูกหยุดแล้ว")
    } else if cancelled {
        "ยกเลิกคำสั่งแล้ว".to_string()
    } else if ok {
        "รันคำสั่งสำเร็จ (exit code 0)".to_string()
    } else {
        match exit_code {
            Some(c) => format!("คำสั่งจบด้วย exit code {c}"),
            None => "คำสั่งจบโดยไม่มี exit code".to_string(),
        }
    };

    (
        ok,
        summary,
        json!({
            "ok": ok,
            "kind": "terminal",
            "command": command,
            "cwd": cwd.display().to_string(),
            "exit_code": exit_code,
            "timed_out": timed_out,
            "cancelled": cancelled,
            "duration_ms": duration_ms,
            "stdout": stdout,
            "stderr": stderr,
            "truncated": out_clipped || err_clipped,
            "permission_denied": stderr.to_lowercase().contains("permission denied"),
        }),
    )
}

pub fn read_file(state: &AppState, args: &Value) -> (bool, String, Value) {
    let raw = args["path"].as_str().unwrap_or("").trim();
    if raw.is_empty() {
        return fail("ต้องระบุ path", "missing_path");
    }
    let path = resolve_path(&workspace_dir(state), raw);
    let max_chars = args["max_chars"]
        .as_u64()
        .unwrap_or(READ_DEFAULT_CHARS as u64)
        .clamp(500, 40_000) as usize;

    let meta = match std::fs::metadata(&path) {
        Ok(m) => m,
        Err(e) => {
            return (
                false,
                format!("เปิดไฟล์ไม่ได้: {e}"),
                json!({ "ok": false, "error": "stat_failed", "path": path.display().to_string() }),
            );
        }
    };
    if !meta.is_file() {
        return (
            false,
            "path นี้ไม่ใช่ไฟล์".into(),
            json!({ "ok": false, "error": "not_a_file", "path": path.display().to_string() }),
        );
    }

    let mut buf: Vec<u8> = Vec::new();
    let read_res = std::fs::File::open(&path).and_then(|f| f.take(READ_MAX_BYTES).read_to_end(&mut buf));
    if let Err(e) = read_res {
        return (
            false,
            format!("อ่านไฟล์ไม่ได้: {e}"),
            json!({ "ok": false, "error": "read_failed", "path": path.display().to_string() }),
        );
    }
    if buf.contains(&0) {
        return (
            false,
            "ไฟล์นี้เป็นไบนารี อ่านเป็นข้อความไม่ได้".into(),
            json!({ "ok": false, "error": "binary_file", "path": path.display().to_string(), "size": meta.len() }),
        );
    }

    let text = String::from_utf8_lossy(&buf).to_string();
    let total_chars = text.chars().count();
    let shown: String = text.chars().take(max_chars).collect();
    let truncated = total_chars > max_chars || meta.len() > READ_MAX_BYTES;
    (
        true,
        format!("อ่านไฟล์แล้ว ({} ตัวอักษร)", shown.chars().count()),
        json!({
            "ok": true,
            "path": path.display().to_string(),
            "size": meta.len(),
            "truncated": truncated,
            "content": shown,
        }),
    )
}

pub fn write_file(state: &AppState, args: &Value) -> (bool, String, Value) {
    let raw = args["path"].as_str().unwrap_or("").trim();
    if raw.is_empty() {
        return fail("ต้องระบุ path", "missing_path");
    }
    let Some(content) = args["content"].as_str() else {
        return fail("ต้องระบุ content", "missing_content");
    };
    if content.len() > WRITE_MAX_BYTES {
        return fail("เนื้อหายาวเกิน 1 MB ต่อครั้ง ให้แบ่งเขียนหลายครั้ง (append)", "too_large");
    }
    let append = args["append"].as_bool().unwrap_or(false);
    let path = resolve_path(&workspace_dir(state), raw);

    if path.is_dir() {
        return (
            false,
            "path นี้เป็นโฟลเดอร์ ไม่ใช่ไฟล์".into(),
            json!({ "ok": false, "error": "is_a_directory", "path": path.display().to_string() }),
        );
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                return (
                    false,
                    format!("สร้างโฟลเดอร์ไม่ได้: {e}"),
                    json!({ "ok": false, "error": "mkdir_failed", "path": path.display().to_string() }),
                );
            }
        }
    }

    let mut opts = std::fs::OpenOptions::new();
    opts.create(true);
    if append {
        opts.append(true);
    } else {
        opts.write(true).truncate(true);
    }
    let res = opts
        .open(&path)
        .and_then(|mut f| f.write_all(content.as_bytes()));
    match res {
        Ok(()) => (
            true,
            format!(
                "{}ไฟล์แล้ว ({} ไบต์)",
                if append { "เขียนต่อท้าย" } else { "เขียน" },
                content.len()
            ),
            json!({
                "ok": true,
                "path": path.display().to_string(),
                "bytes_written": content.len(),
                "appended": append,
            }),
        ),
        Err(e) => (
            false,
            format!("เขียนไฟล์ไม่ได้: {e}"),
            json!({ "ok": false, "error": "write_failed", "path": path.display().to_string() }),
        ),
    }
}

pub fn list_dir(state: &AppState, args: &Value) -> (bool, String, Value) {
    let base = workspace_dir(state);
    let path = match args["path"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) => resolve_path(&base, p),
        None => base,
    };
    let rd = match std::fs::read_dir(&path) {
        Ok(rd) => rd,
        Err(e) => {
            return (
                false,
                format!("เปิดโฟลเดอร์ไม่ได้: {e}"),
                json!({ "ok": false, "error": "read_dir_failed", "path": path.display().to_string() }),
            );
        }
    };

    // (is_dir, name, size)
    let mut entries: Vec<(bool, String, u64)> = rd
        .filter_map(|e| e.ok())
        .map(|e| {
            let meta = e.metadata().ok();
            let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
            let size = meta.map(|m| m.len()).unwrap_or(0);
            (is_dir, e.file_name().to_string_lossy().to_string(), size)
        })
        .collect();
    entries.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase())));

    let total = entries.len();
    let truncated = total > LIST_MAX_ENTRIES;
    let items: Vec<Value> = entries
        .into_iter()
        .take(LIST_MAX_ENTRIES)
        .map(|(is_dir, name, size)| {
            if is_dir {
                json!({ "name": name, "type": "dir" })
            } else {
                json!({ "name": name, "type": "file", "size": size })
            }
        })
        .collect();

    (
        true,
        format!("พบ {total} รายการ"),
        json!({
            "ok": true,
            "path": path.display().to_string(),
            "total": total,
            "truncated": truncated,
            "entries": items,
        }),
    )
}

/// ข้อความ preview แบบเทอร์มินัลสำหรับแสดงในหน้าเว็บ (ไม่ใช่ JSON ดิบ)
/// สรุปผลในตัว (ไม่ใช้ AI) ของผลลัพธ์ run_command: (markdown, ข้อความล้วน)
pub fn digest(val: &Value) -> Option<(String, String)> {
    if val["kind"].as_str() != Some("terminal") {
        return None;
    }
    let command = val["command"].as_str().unwrap_or("");
    let code = val["exit_code"].as_i64();
    let timed_out = val["timed_out"].as_bool().unwrap_or(false);
    let stdout = val["stdout"].as_str().unwrap_or("");
    let stderr = val["stderr"].as_str().unwrap_or("");
    let ms = val["duration_ms"].as_u64();
    Some((
        crate::terminal_summary::summarize(command, code, timed_out, stdout, stderr, ms),
        crate::terminal_summary::summarize_plain(command, code, timed_out, stdout, stderr, ms),
    ))
}

pub fn preview_text(val: &Value, max_chars: usize) -> Option<String> {
    if val["kind"].as_str() != Some("terminal") {
        return None;
    }
    let mut out = String::new();
    if let Some((_, plain)) = digest(val) {
        out.push_str(&plain);
        out.push_str("\n\n── เอาต์พุตดิบ ──\n");
    }
    if let Some(s) = val["stdout"].as_str().filter(|s| !s.is_empty()) {
        out.push_str(s.trim_end());
        out.push('\n');
    }
    if let Some(s) = val["stderr"].as_str().filter(|s| !s.is_empty()) {
        out.push_str(s.trim_end());
        out.push('\n');
    }
    if out.is_empty() {
        out.push_str("(ไม่มีเอาต์พุต)\n");
    }
    if val["timed_out"].as_bool() == Some(true) {
        out.push_str("[timeout]\n");
    }
    match val["exit_code"].as_i64() {
        Some(c) => out.push_str(&format!("[exit {c}]")),
        None => out.push_str("[exit ?]"),
    }
    if out.chars().count() > max_chars {
        let cut: String = out.chars().take(max_chars).collect();
        Some(format!("{cut}\n... (truncated)"))
    } else {
        Some(out)
    }
}

#[cfg(test)]
mod skill_link_tests {
    use super::*;
    use crate::models::SkillRecord;

    fn rec(name: &str, always: bool) -> SkillRecord {
        SkillRecord {
            id: format!("id_{name}"),
            name: name.into(),
            description: format!("desc of {name}"),
            content: "x".repeat(600),
            enabled: true,
            always_active: always,
            linked_skill_ids: Vec::new(),
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    #[test]
    fn catalogue_lists_only_on_demand_skills() {
        let out = skills_catalogue(&[rec("roblox-ui", false), rec("ponytail", true)]);
        assert!(out.contains("use_skill"));
        assert!(out.contains("- roblox-ui: desc of roblox-ui"));
        assert!(!out.contains("ponytail"));
        assert!(skills_catalogue(&[rec("only-always", true)]).is_empty());
    }

    #[test]
    fn bundled_default_skills_reference_the_scripts_env_var() {
        // every skill marked "Terminal mode" must tell the model where the scripts are
        for d in crate::default_skills::DEFAULTS {
            if d.description.contains("Terminal mode") {
                assert!(d.content.contains("RYZEX_SKILLS_DIR"), "{} lacks the env var", d.name);
            }
        }
    }
}
