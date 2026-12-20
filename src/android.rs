//! Android entry point: the Rust backend (axum + SQLite + AI agent) is built as a
//! `cdylib` and started from Kotlin through JNI. The UI is the embedded React app,
//! shown in a native `android.webkit.WebView` pointed at the loopback server.
#![cfg(target_os = "android")]

mod ai;
mod assets;
mod default_skills;
mod localai;
mod mapindex;
mod memory;
mod models;
mod opencode;
mod roblox_api;
mod roblox_bridge;
mod routes;
mod skill_scripts;
mod state;
mod store;
mod terminal;
mod terminal_summary;
#[cfg(target_os = "android")]
mod toolbox;
mod tools;

use anyhow::{Context, Result};
use jni::objects::{JClass, JString};
use jni::sys::jint;
use jni::JNIEnv;
use rand::RngCore;
use state::AppState;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use store::AppStore;
use tokio::net::TcpListener;

static PORT: Mutex<Option<u16>> = Mutex::new(None);
static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

fn generate_session_token() -> String {
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

fn start_server(data_dir: PathBuf, preferred_port: u16) -> Result<u16> {
    let mut guard = PORT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(port) = *guard {
        return Ok(port);
    }

    std::fs::create_dir_all(&data_dir).ok();
    let db_path = data_dir.join("ryzex_dex_ai.db");
    let store = AppStore::open(&db_path).context("failed to initialize SQLite store")?;
    let settings = store.get_settings().unwrap_or_default();
    let wanted_port = if preferred_port != 0 {
        preferred_port
    } else {
        settings.bridge_port
    };

    let rt = RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("failed to start Tokio runtime")
    });

    let state = AppState::new(store, generate_session_token(), data_dir, wanted_port, None);
    let server_state = state.clone();

    let port = rt.block_on(async move {
        let listener = match TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], wanted_port))).await {
            Ok(l) => l,
            Err(_) => TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).await?,
        };
        let port = listener.local_addr()?.port();
        *server_state.bound_port.lock().expect("port lock") = port;
        let router = routes::build_router(server_state);
        tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        Ok::<u16, anyhow::Error>(port)
    })?;

    *guard = Some(port);
    Ok(port)
}

/// Kotlin: `NativeBridge.start(dataDir: String, preferredPort: Int): Int`
/// Returns the bound loopback port, or -1 on failure. Safe to call repeatedly.
#[no_mangle]
pub extern "system" fn Java_com_ryzex_dexai_NativeBridge_start<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
    preferred_port: jint,
) -> jint {
    let dir: String = match env.get_string(&data_dir) {
        Ok(s) => s.into(),
        Err(_) => return -1,
    };
    let preferred = u16::try_from(preferred_port).unwrap_or(0);
    let result = std::panic::catch_unwind(|| start_server(PathBuf::from(dir), preferred));
    match result {
        Ok(Ok(port)) => port as jint,
        _ => -1,
    }
}
