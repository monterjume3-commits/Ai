//! Built-in Local AI: runs `llama-server` (llama.cpp, MIT) on the device and exposes it
//! to the app as an OpenAI-compatible provider.
//!
//! * Android APK: the CI bakes `libllama_server.so` into the APK; Kotlin exports its
//!   folder in `RYZEX_NATIVE_LIB_DIR` before the backend starts.
//! * Termux / desktop: falls back to `llama-server` found on `PATH`
//!   (or the file named in `RYZEX_LLAMA_SERVER`).
//!
//! Models are plain `.gguf` files kept in `<data_dir>/models`. The download list only
//! offers models released under permissive licences (Apache-2.0); any other GGUF can be
//! added with a direct link or an absolute file path.

use crate::models::ProviderConfig;
use crate::state::AppState;
use axum::extract::{Path as AxPath, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Mutex as AsyncMutex;
use tokio_util::sync::CancellationToken;

/// Loopback port of the managed llama-server (kept away from the usual 8080).
pub const LOCAL_AI_PORT: u16 = 18080;
pub const PROVIDER_ID: &str = "local_ai";

pub struct CatalogItem {
    pub id: &'static str,
    pub name: &'static str,
    pub file: &'static str,
    pub url: &'static str,
    pub size_mb: u32,
    pub note: &'static str,
    /// RAM (MB) the phone should have for this model at the default 4096 context.
    pub min_ram_mb: u32,
    /// Rough capability tier (higher = smarter, slower, needs more RAM).
    pub tier: u8,
}

pub const CATALOG: &[CatalogItem] = &[
    CatalogItem {
        id: "qwen2.5-0.5b",
        name: "Qwen2.5 0.5B Instruct (เบาสุด)",
        file: "qwen2.5-0.5b-instruct-q4_k_m.gguf",
        url: "https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF/resolve/main/qwen2.5-0.5b-instruct-q4_k_m.gguf",
        size_mb: 400,
        note: "Apache-2.0 · เร็วมาก แต่เรียกเครื่องมือได้ไม่แม่น",
        min_ram_mb: 1024,
        tier: 1,
    },
    CatalogItem {
        id: "qwen2.5-1.5b",
        name: "Qwen2.5 1.5B Instruct",
        file: "qwen2.5-1.5b-instruct-q4_k_m.gguf",
        url: "https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/main/qwen2.5-1.5b-instruct-q4_k_m.gguf",
        size_mb: 1120,
        note: "Apache-2.0 · สมดุลความเร็วกับความฉลาด · แรมประมาณ 2 GB",
        min_ram_mb: 2048,
        tier: 2,
    },
    CatalogItem {
        id: "qwen2.5-coder-1.5b",
        name: "Qwen2.5 Coder 1.5B Instruct",
        file: "qwen2.5-coder-1.5b-instruct-q4_k_m.gguf",
        url: "https://huggingface.co/Qwen/Qwen2.5-Coder-1.5B-Instruct-GGUF/resolve/main/qwen2.5-coder-1.5b-instruct-q4_k_m.gguf",
        size_mb: 1120,
        note: "Apache-2.0 · เน้นเขียนโค้ด (Luau) · แรมประมาณ 2 GB",
        min_ram_mb: 2048,
        tier: 2,
    },
    CatalogItem {
        id: "qwen2.5-3b",
        name: "Qwen2.5 3B Instruct",
        file: "qwen2.5-3b-instruct-q4_k_m.gguf",
        url: "https://huggingface.co/Qwen/Qwen2.5-3B-Instruct-GGUF/resolve/main/qwen2.5-3b-instruct-q4_k_m.gguf",
        size_mb: 2000,
        note: "ฉลาดขึ้นชัดเจน เรียกเครื่องมือแม่นกว่า · ช้ากว่า · แรมประมาณ 3.5 GB",
        min_ram_mb: 3584,
        tier: 3,
    },
    CatalogItem {
        id: "qwen2.5-coder-3b",
        name: "Qwen2.5 Coder 3B Instruct",
        file: "qwen2.5-coder-3b-instruct-q4_k_m.gguf",
        url: "https://huggingface.co/Qwen/Qwen2.5-Coder-3B-Instruct-GGUF/resolve/main/qwen2.5-coder-3b-instruct-q4_k_m.gguf",
        size_mb: 2000,
        note: "เน้นเขียนโค้ด (Luau) · แรมประมาณ 3.5 GB",
        min_ram_mb: 3584,
        tier: 3,
    },
    CatalogItem {
        id: "qwen3-4b",
        name: "Qwen3 4B",
        file: "Qwen3-4B-Q4_K_M.gguf",
        url: "https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/main/Qwen3-4B-Q4_K_M.gguf",
        size_mb: 2500,
        note: "Apache-2.0 · ฉลาดสุดในรายการ ภาษาไทยดีกว่า แต่ช้าและต้องใช้ llama-server รุ่นใหม่ · แรมประมาณ 4.5 GB",
        min_ram_mb: 4608,
        tier: 4,
    },
];

// ---------------------------------------------------------------- RAM check

/// (total_mb, available_mb) parsed from the text of `/proc/meminfo`.
fn parse_meminfo(text: &str) -> Option<(u64, u64)> {
    let kb = |key: &str| -> Option<u64> {
        text.lines().find_map(|l| {
            let rest = l.strip_prefix(key)?;
            rest.split_whitespace().next()?.parse::<u64>().ok()
        })
    };
    let total = kb("MemTotal:")? / 1024;
    let avail = kb("MemAvailable:")? / 1024;
    Some((total, avail))
}

/// Device RAM in MB as (total, available). Works on Linux, Android and Termux;
/// returns None where `/proc/meminfo` does not exist (e.g. Windows).
pub fn read_ram_mb() -> Option<(u64, u64)> {
    parse_meminfo(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

/// "ok" = enough free RAM now, "tight" = fits the device but free RAM is low
/// right now (close other apps), "no" = device RAM too small, "unknown".
pub fn ram_fit(min_ram_mb: u32, ram: Option<(u64, u64)>) -> &'static str {
    let Some((total, avail)) = ram else {
        return "unknown";
    };
    let need = min_ram_mb as u64;
    if total < need {
        "no"
    } else if avail < need {
        "tight"
    } else {
        "ok"
    }
}

/// Best model for this device: the highest tier that fits in free RAM (first in
/// catalog order on ties). If nothing fits right now, the smallest model that
/// still fits the device's total RAM. None when RAM is unknown or too small.
pub fn recommend_model(ram: Option<(u64, u64)>) -> Option<&'static str> {
    if ram.is_none() {
        return None;
    }
    let mut best: Option<&CatalogItem> = None;
    for c in CATALOG {
        if ram_fit(c.min_ram_mb, ram) == "ok" && best.map_or(true, |b| c.tier > b.tier) {
            best = Some(c);
        }
    }
    if best.is_none() {
        for c in CATALOG {
            if ram_fit(c.min_ram_mb, ram) == "tight" && best.map_or(true, |b| c.tier < b.tier) {
                best = Some(c);
            }
        }
    }
    best.map(|c| c.id)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalAiConfig {
    /// File name inside the models folder, or an absolute path to a `.gguf`.
    #[serde(default)]
    pub model: String,
    #[serde(default = "default_ctx")]
    pub ctx: u32,
    /// 0 = automatic.
    #[serde(default)]
    pub threads: u32,
    /// Extra llama-server arguments, split on whitespace.
    #[serde(default)]
    pub extra_args: String,
}

/// Upper bound accepted for the context length (tokens). Larger values need a lot of RAM
/// for the KV cache, so the UI warns before the user picks them.
pub const MAX_CTX: u32 = 131072;

fn default_ctx() -> u32 {
    4096
}

impl Default for LocalAiConfig {
    fn default() -> Self {
        Self {
            model: String::new(),
            ctx: default_ctx(),
            threads: 0,
            extra_args: String::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
struct DownloadState {
    active: bool,
    done: bool,
    file: String,
    downloaded: u64,
    total: u64,
    error: Option<String>,
}

struct Runtime {
    child: AsyncMutex<Option<tokio::process::Child>>,
    download: Mutex<DownloadState>,
    cancel: Mutex<Option<CancellationToken>>,
}

static RT: OnceLock<Runtime> = OnceLock::new();

fn rt() -> &'static Runtime {
    RT.get_or_init(|| Runtime {
        child: AsyncMutex::new(None),
        download: Mutex::new(DownloadState::default()),
        cancel: Mutex::new(None),
    })
}

fn dl_update(f: impl FnOnce(&mut DownloadState)) {
    let mut g = rt().download.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut g);
}

fn dl_fail(msg: String) {
    dl_update(|d| {
        d.active = false;
        d.done = false;
        d.error = Some(msg);
    });
}

// ---------------------------------------------------------------- paths & config

fn models_dir(state: &AppState) -> PathBuf {
    state.data_dir.join("models")
}

fn config_path(state: &AppState) -> PathBuf {
    state.data_dir.join("localai.json")
}

fn log_path(state: &AppState) -> PathBuf {
    state.data_dir.join("localai.log")
}

fn load_config(state: &AppState) -> LocalAiConfig {
    std::fs::read_to_string(config_path(state))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Context window (tokens) the managed llama-server is configured with.
pub fn configured_ctx(state: &AppState) -> u32 {
    load_config(state).ctx.clamp(512, MAX_CTX)
}

fn save_config(state: &AppState, cfg: &LocalAiConfig) -> std::io::Result<()> {
    std::fs::create_dir_all(&state.data_dir)?;
    let text = serde_json::to_string_pretty(cfg).unwrap_or_else(|_| "{}".to_string());
    std::fs::write(config_path(state), text)
}

/// Where to find llama-server: explicit env var, the APK's native library folder, then PATH.
fn llama_binary() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("RYZEX_LLAMA_SERVER") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(dir) = std::env::var("RYZEX_NATIVE_LIB_DIR") {
        let p = Path::new(&dir).join("libllama_server.so");
        if p.is_file() {
            return Some(p);
        }
    }
    let exe = if cfg!(windows) {
        "llama-server.exe"
    } else {
        "llama-server"
    };
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(exe))
        .find(|p| p.is_file())
}

fn resolve_model(state: &AppState, cfg: &LocalAiConfig) -> Option<PathBuf> {
    let m = cfg.model.trim();
    if m.is_empty() {
        return None;
    }
    let p = if Path::new(m).is_absolute() {
        PathBuf::from(m)
    } else {
        models_dir(state).join(m)
    };
    if p.is_file() {
        Some(p)
    } else {
        None
    }
}

/// Plain `name.gguf` only: letters, digits, `-`, `_`, `.`; never a path.
pub fn sanitize_filename(raw: &str) -> Option<String> {
    let name = raw.trim().rsplit('/').next().unwrap_or("").to_string();
    if name.is_empty() || name.len() > 120 || name.starts_with('.') {
        return None;
    }
    if !name.to_ascii_lowercase().ends_with(".gguf") {
        return None;
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return None;
    }
    Some(name)
}

fn auto_threads() -> usize {
    let n = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    (n / 2).clamp(2, 6)
}

pub fn build_args(model: &Path, cfg: &LocalAiConfig, port: u16) -> Vec<String> {
    let threads = if cfg.threads == 0 {
        auto_threads()
    } else {
        cfg.threads.clamp(1, 32) as usize
    };
    let mut args: Vec<String> = vec![
        "-m".into(),
        model.to_string_lossy().into_owned(),
        "--host".into(),
        "127.0.0.1".into(),
        "--port".into(),
        port.to_string(),
        "-c".into(),
        cfg.ctx.clamp(512, MAX_CTX).to_string(),
        "-t".into(),
        threads.to_string(),
        "--parallel".into(),
        "1".into(),
        "--jinja".into(),
        "--no-warmup".into(),
    ];
    args.extend(cfg.extra_args.split_whitespace().map(str::to_string));
    args
}

// ---------------------------------------------------------------- process control

async fn health_code(state: &AppState, port: u16) -> Option<u16> {
    state
        .http
        .get(format!("http://127.0.0.1:{port}/health"))
        .timeout(Duration::from_secs(2))
        .send()
        .await
        .ok()
        .map(|r| r.status().as_u16())
}

fn ensure_provider(state: &AppState, port: u16) {
    let base_url = format!("http://127.0.0.1:{port}/v1");
    if let Ok(Some(existing)) = state.store.get_provider(PROVIDER_ID) {
        if existing.base_url == base_url && existing.enabled {
            return;
        }
    }
    let prov = ProviderConfig {
        id: PROVIDER_ID.to_string(),
        name: "Local AI (ในเครื่อง)".to_string(),
        kind: "openai_compat".to_string(),
        base_url,
        api_key: String::new(),
        default_model: "local".to_string(),
        models: vec!["local".to_string()],
        enabled: true,
        created_at: chrono::Utc::now().to_rfc3339(),
    };
    let _ = state.store.upsert_provider(&prov);
}

async fn start_server(state: &AppState) -> Result<u16, String> {
    let port = LOCAL_AI_PORT;
    if health_code(state, port).await.is_some() {
        ensure_provider(state, port);
        return Ok(port);
    }
    let cfg = load_config(state);
    let bin = llama_binary().ok_or_else(|| {
        "ไม่พบ llama-server ในเครื่องนี้ (บน Termux ให้ลง `pkg install llama-cpp` หรือตั้ง RYZEX_LLAMA_SERVER)"
            .to_string()
    })?;
    let model =
        resolve_model(state, &cfg).ok_or_else(|| "ยังไม่ได้เลือกหรือดาวน์โหลดโมเดล".to_string())?;

    let mut guard = rt().child.lock().await;
    if let Some(child) = guard.as_mut() {
        if matches!(child.try_wait(), Ok(None)) {
            return Ok(port); // already starting
        }
    }
    std::fs::create_dir_all(&state.data_dir).ok();
    let log = std::fs::File::create(log_path(state)).map_err(|e| e.to_string())?;
    let log_err = log.try_clone().map_err(|e| e.to_string())?;
    let mut cmd = tokio::process::Command::new(&bin);
    cmd.args(build_args(&model, &cfg, port))
        .stdin(Stdio::null())
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(log_err))
        .kill_on_drop(true);
    let child = cmd
        .spawn()
        .map_err(|e| format!("เริ่ม llama-server ไม่ได้: {e}"))?;
    *guard = Some(child);
    drop(guard);
    ensure_provider(state, port);
    Ok(port)
}

async fn stop_server() -> bool {
    let mut guard = rt().child.lock().await;
    match guard.take() {
        Some(mut child) => {
            let _ = child.kill().await;
            true
        }
        None => false,
    }
}

fn log_tail(state: &AppState) -> String {
    let bytes = std::fs::read(log_path(state)).unwrap_or_default();
    let start = bytes.len().saturating_sub(3000);
    let text = String::from_utf8_lossy(&bytes[start..]).into_owned();
    let lines: Vec<&str> = text.lines().collect();
    let from = lines.len().saturating_sub(15);
    lines[from..].join("\n")
}

// ---------------------------------------------------------------- download

async fn download_task(state: AppState, url: String, file: String, cancel: CancellationToken) {
    let dir = models_dir(&state);
    if let Err(e) = tokio::fs::create_dir_all(&dir).await {
        dl_fail(format!("สร้างโฟลเดอร์โมเดลไม่ได้: {e}"));
        return;
    }
    let final_path = dir.join(&file);
    let part = dir.join(format!("{file}.part"));
    let existing = tokio::fs::metadata(&part)
        .await
        .map(|m| m.len())
        .unwrap_or(0);

    let mut req = state.http.get(&url);
    if existing > 0 {
        req = req.header(reqwest::header::RANGE, format!("bytes={existing}-"));
    }
    let resp = match req.send().await {
        Ok(r) => r,
        Err(e) => {
            dl_fail(format!("ต่ออินเทอร์เน็ตไม่ได้: {e}"));
            return;
        }
    };
    let code = resp.status().as_u16();
    let (mut downloaded, total, append) = if code == 206 {
        (existing, existing + resp.content_length().unwrap_or(0), true)
    } else if resp.status().is_success() {
        (0u64, resp.content_length().unwrap_or(0), false)
    } else if code == 416 {
        let _ = tokio::fs::remove_file(&part).await;
        dl_fail("ไฟล์ที่โหลดค้างไว้เสีย ลบให้แล้ว กดดาวน์โหลดใหม่อีกครั้ง".to_string());
        return;
    } else {
        dl_fail(format!("เซิร์ฟเวอร์ตอบ HTTP {code}"));
        return;
    };
    dl_update(|d| {
        d.downloaded = downloaded;
        d.total = total;
    });

    let mut out = match tokio::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(append)
        .truncate(!append)
        .open(&part)
        .await
    {
        Ok(f) => f,
        Err(e) => {
            dl_fail(format!("เขียนไฟล์ไม่ได้: {e}"));
            return;
        }
    };

    let mut stream = resp.bytes_stream();
    loop {
        tokio::select! {
            _ = cancel.cancelled() => {
                let _ = out.flush().await;
                dl_fail("ยกเลิกแล้ว (ส่วนที่โหลดไว้ยังอยู่ กดดาวน์โหลดอีกครั้งเพื่อต่อ)".to_string());
                return;
            }
            next = stream.next() => {
                match next {
                    Some(Ok(chunk)) => {
                        if let Err(e) = out.write_all(&chunk).await {
                            dl_fail(format!("เขียนไฟล์ไม่ได้ (พื้นที่เต็มหรือเปล่า?): {e}"));
                            return;
                        }
                        downloaded += chunk.len() as u64;
                        dl_update(|d| d.downloaded = downloaded);
                    }
                    Some(Err(e)) => {
                        let _ = out.flush().await;
                        dl_fail(format!("ดาวน์โหลดขาดช่วง: {e} (กดดาวน์โหลดอีกครั้งเพื่อต่อ)"));
                        return;
                    }
                    None => break,
                }
            }
        }
    }
    let _ = out.flush().await;
    drop(out);

    if total > 0 && downloaded < total {
        dl_fail("ไฟล์ไม่ครบ กดดาวน์โหลดอีกครั้งเพื่อต่อ".to_string());
        return;
    }
    // A GGUF file starts with the magic bytes "GGUF"; anything else is an error page.
    let magic_ok = match tokio::fs::File::open(&part).await {
        Ok(mut f) => {
            let mut b = [0u8; 4];
            f.read_exact(&mut b).await.is_ok() && &b == b"GGUF"
        }
        Err(_) => false,
    };
    if !magic_ok {
        let _ = tokio::fs::remove_file(&part).await;
        dl_fail("ไฟล์ที่ได้ไม่ใช่โมเดล GGUF (ลิงก์อาจผิด)".to_string());
        return;
    }
    if let Err(e) = tokio::fs::rename(&part, &final_path).await {
        dl_fail(format!("ย้ายไฟล์ไม่ได้: {e}"));
        return;
    }

    let mut cfg = load_config(&state);
    cfg.model = file.clone();
    let _ = save_config(&state, &cfg);
    dl_update(|d| {
        d.active = false;
        d.done = true;
        d.error = None;
    });
}

// ---------------------------------------------------------------- HTTP routes

fn err(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(json!({ "error": msg.into() }))).into_response()
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/localai/status", get(status_route))
        .route("/api/localai/config", post(config_route))
        .route("/api/localai/download", post(download_route))
        .route("/api/localai/download/cancel", post(download_cancel_route))
        .route("/api/localai/start", post(start_route))
        .route("/api/localai/stop", post(stop_route))
        .route("/api/localai/models/{name}", delete(model_delete_route))
}

async fn status_json(state: &AppState) -> Value {
    let cfg = load_config(state);
    let bin = llama_binary();
    let model = resolve_model(state, &cfg);

    let running = {
        let mut g = rt().child.lock().await;
        let polled = g.as_mut().map(|c| c.try_wait());
        match polled {
            Some(Ok(None)) => true,
            Some(_) => {
                *g = None;
                false
            }
            None => false,
        }
    };
    let code = health_code(state, LOCAL_AI_PORT).await;
    let status = if code == Some(200) {
        "ready"
    } else if running || code == Some(503) {
        "loading"
    } else if bin.is_none() {
        "no_binary"
    } else if model.is_none() {
        "no_model"
    } else {
        "stopped"
    };

    let mut installed: Vec<Value> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(models_dir(state)) {
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.to_ascii_lowercase().ends_with(".gguf") {
                continue;
            }
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            installed.push(json!({ "name": name, "size": size }));
        }
    }
    installed.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));

    let ram = read_ram_mb();
    let catalog: Vec<Value> = CATALOG
        .iter()
        .map(|c| {
            json!({
                "id": c.id, "name": c.name, "file": c.file,
                "size_mb": c.size_mb, "note": c.note,
                "min_ram_mb": c.min_ram_mb, "tier": c.tier,
                "fit": ram_fit(c.min_ram_mb, ram),
            })
        })
        .collect();
    let download = rt()
        .download
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();

    json!({
        "status": status,
        "binary": bin.map(|p| p.to_string_lossy().into_owned()),
        "port": LOCAL_AI_PORT,
        "base_url": format!("http://127.0.0.1:{LOCAL_AI_PORT}/v1"),
        "config": cfg,
        "auto_threads": auto_threads(),
        "models": installed,
        "catalog": catalog,
        "ram": ram.map(|(t, a)| json!({ "total_mb": t, "available_mb": a })),
        "recommended": recommend_model(ram),
        "download": download,
        "log_tail": if status == "ready" { String::new() } else { log_tail(state) },
    })
}

async fn status_route(State(state): State<AppState>) -> Json<Value> {
    Json(status_json(&state).await)
}

#[derive(Deserialize)]
struct ConfigBody {
    model: Option<String>,
    ctx: Option<u32>,
    threads: Option<u32>,
    extra_args: Option<String>,
}

async fn config_route(State(state): State<AppState>, Json(body): Json<ConfigBody>) -> Response {
    let mut cfg = load_config(&state);
    if let Some(m) = body.model {
        let m = m.trim().to_string();
        if m.is_empty() {
            cfg.model = m;
        } else if Path::new(&m).is_absolute() {
            if !m.to_ascii_lowercase().ends_with(".gguf") {
                return err(StatusCode::BAD_REQUEST, "path ต้องเป็นไฟล์ .gguf");
            }
            if !Path::new(&m).is_file() {
                return err(StatusCode::BAD_REQUEST, "ไม่พบไฟล์นี้ในเครื่อง");
            }
            cfg.model = m;
        } else {
            match sanitize_filename(&m) {
                Some(name) if models_dir(&state).join(&name).is_file() => cfg.model = name,
                _ => return err(StatusCode::BAD_REQUEST, "ไม่พบโมเดลชื่อนี้ในโฟลเดอร์โมเดล"),
            }
        }
    }
    if let Some(c) = body.ctx {
        cfg.ctx = c.clamp(512, MAX_CTX);
    }
    if let Some(t) = body.threads {
        cfg.threads = t.min(32);
    }
    if let Some(a) = body.extra_args {
        cfg.extra_args = a.chars().take(300).collect();
    }
    match save_config(&state, &cfg) {
        Ok(()) => Json(json!({ "config": cfg })).into_response(),
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

#[derive(Deserialize)]
struct DownloadBody {
    id: Option<String>,
    url: Option<String>,
}

async fn download_route(
    State(state): State<AppState>,
    Json(body): Json<DownloadBody>,
) -> Response {
    let (url, file) = if let Some(id) = body.id.as_deref().filter(|s| !s.is_empty()) {
        match CATALOG.iter().find(|c| c.id == id) {
            Some(c) => (c.url.to_string(), c.file.to_string()),
            None => return err(StatusCode::BAD_REQUEST, "ไม่รู้จักโมเดลนี้"),
        }
    } else if let Some(url) = body.url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if !url.starts_with("https://") {
            return err(StatusCode::BAD_REQUEST, "ลิงก์ต้องขึ้นต้นด้วย https://");
        }
        let path_part = url.split(['?', '#']).next().unwrap_or("");
        match sanitize_filename(path_part) {
            Some(f) => (url.to_string(), f),
            None => {
                return err(
                    StatusCode::BAD_REQUEST,
                    "ลิงก์ต้องชี้ไปที่ไฟล์ .gguf โดยตรง (ชื่อไฟล์ใช้ได้แค่ a-z 0-9 - _ .)",
                )
            }
        }
    } else {
        return err(StatusCode::BAD_REQUEST, "ต้องระบุ id หรือ url");
    };

    {
        let mut d = rt().download.lock().unwrap_or_else(|e| e.into_inner());
        if d.active {
            return err(StatusCode::CONFLICT, "กำลังดาวน์โหลดอยู่");
        }
        *d = DownloadState {
            active: true,
            file: file.clone(),
            ..Default::default()
        };
    }
    let token = CancellationToken::new();
    *rt().cancel.lock().unwrap_or_else(|e| e.into_inner()) = Some(token.clone());
    tokio::spawn(download_task(state, url, file.clone(), token));
    Json(json!({ "ok": true, "file": file })).into_response()
}

async fn download_cancel_route() -> Json<Value> {
    let token = rt().cancel.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(t) = token {
        t.cancel();
    }
    Json(json!({ "ok": true }))
}

async fn start_route(State(state): State<AppState>) -> Response {
    match start_server(&state).await {
        Ok(port) => Json(json!({ "ok": true, "port": port })).into_response(),
        Err(e) => err(StatusCode::BAD_REQUEST, e),
    }
}

async fn stop_route() -> Json<Value> {
    let stopped = stop_server().await;
    Json(json!({ "ok": true, "stopped": stopped }))
}

async fn model_delete_route(
    State(state): State<AppState>,
    AxPath(name): AxPath<String>,
) -> Response {
    let Some(file) = sanitize_filename(&name) else {
        return err(StatusCode::BAD_REQUEST, "ชื่อไฟล์ไม่ถูกต้อง");
    };
    let cfg = load_config(&state);
    if cfg.model == file && rt().child.lock().await.is_some() {
        return err(StatusCode::CONFLICT, "โมเดลนี้กำลังใช้อยู่ กดหยุดก่อน");
    }
    match std::fs::remove_file(models_dir(&state).join(&file)) {
        Ok(()) => {
            if cfg.model == file {
                let mut cfg = cfg;
                cfg.model.clear();
                let _ = save_config(&state, &cfg);
            }
            Json(json!({ "ok": true })).into_response()
        }
        Err(e) => err(StatusCode::NOT_FOUND, e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filename_rules() {
        assert_eq!(
            sanitize_filename("model-Q4_K_M.gguf").as_deref(),
            Some("model-Q4_K_M.gguf")
        );
        assert_eq!(
            sanitize_filename("https://h.co/a/b/m.GGUF").as_deref(),
            Some("m.GGUF")
        );
        assert!(sanitize_filename("../evil.gguf").is_some_and(|n| !n.contains('/')));
        assert!(sanitize_filename("notes.txt").is_none());
        assert!(sanitize_filename(".hidden.gguf").is_none());
        assert!(sanitize_filename("sp ace.gguf").is_none());
        assert!(sanitize_filename("").is_none());
    }

    #[test]
    fn catalog_entries_are_valid() {
        for c in CATALOG {
            assert!(c.url.starts_with("https://huggingface.co/"));
            assert_eq!(sanitize_filename(c.file).as_deref(), Some(c.file));
            assert!(c.url.ends_with(c.file));
        }
    }

    #[test]
    fn meminfo_is_parsed() {
        let t = "MemTotal:        5765432 kB\nMemFree:          100000 kB\nMemAvailable:    2048000 kB\n";
        assert_eq!(parse_meminfo(t), Some((5630, 2000)));
        assert_eq!(parse_meminfo("nothing useful"), None);
    }

    #[test]
    fn ram_fit_levels() {
        assert_eq!(ram_fit(2048, None), "unknown");
        assert_eq!(ram_fit(2048, Some((1500, 1400))), "no");
        assert_eq!(ram_fit(2048, Some((4000, 1000))), "tight");
        assert_eq!(ram_fit(2048, Some((4000, 3000))), "ok");
    }

    #[test]
    fn recommendation_follows_ram() {
        assert_eq!(recommend_model(None), None);
        assert_eq!(recommend_model(Some((700, 500))), None);
        assert_eq!(recommend_model(Some((1500, 1200))), Some("qwen2.5-0.5b"));
        // nothing fits in free RAM right now -> smallest model that fits the device
        assert_eq!(recommend_model(Some((3000, 800))), Some("qwen2.5-0.5b"));
        // plenty of RAM -> the highest tier
        let top = CATALOG.iter().map(|c| c.tier).max().unwrap();
        let id = recommend_model(Some((12000, 9000))).unwrap();
        assert_eq!(CATALOG.iter().find(|c| c.id == id).unwrap().tier, top);
    }

    #[test]
    fn catalog_ids_are_unique_and_sane() {
        for (i, c) in CATALOG.iter().enumerate() {
            assert!(c.min_ram_mb as u64 >= c.size_mb as u64);
            assert!(c.tier >= 1);
            assert!(CATALOG.iter().skip(i + 1).all(|o| o.id != c.id && o.file != c.file));
        }
    }

    #[test]
    fn args_are_built_safely() {
        let cfg = LocalAiConfig {
            model: String::new(),
            ctx: 999_999,
            threads: 0,
            extra_args: "--flash-attn  on".to_string(),
        };
        let a = build_args(Path::new("/m/x.gguf"), &cfg, 18080);
        assert_eq!(&a[0..2], ["-m", "/m/x.gguf"]);
        assert!(a.windows(2).any(|w| w == ["--host", "127.0.0.1"]));
        // Values above the cap are clamped to MAX_CTX; values below it pass through untouched.
        assert!(a.windows(2).any(|w| w == ["-c", "131072"]));
        let cfg = LocalAiConfig { ctx: 65_536, ..cfg };
        let a = build_args(Path::new("/m/x.gguf"), &cfg, 18080);
        assert!(a.windows(2).any(|w| w == ["-c", "65536"]));
        assert!(a.contains(&"--jinja".to_string()));
        assert_eq!(&a[a.len() - 2..], ["--flash-attn", "on"]);
    }
}
