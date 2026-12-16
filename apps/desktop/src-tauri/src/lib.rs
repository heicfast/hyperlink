//! Hyperlink desktop app (Tauri 2 shell).
//!
//! Commands are thin: validate → call `hl-app-core` → map errors
//! (project §6.2). No hardware I/O lives here.

use hl_app_core::{Command, SessionEvent, SimSession};

#[tauri::command]
fn ping_device(state: tauri::State<'_, std::sync::Mutex<SimSession>>) -> Result<String, String> {
    let mut session = state.lock().map_err(|e| e.to_string())?;
    let event =
        tauri::async_runtime::block_on(session.run(Command::Ping)).map_err(|e| e.to_string())?;
    match event {
        SessionEvent::FrameExchange { cmd, seq, replied } => Ok(format!(
            "cmd 0x{cmd:02x} · seq {seq} · {}",
            if replied { "acked" } else { "silent" }
        )),
        SessionEvent::SettingChanged { cmd, value } => Ok(format!("setting 0x{cmd:02x} = {value}")),
    }
}

#[tauri::command]
fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Run the desktop app (window, state, command handlers).
pub fn run() {
    tauri::Builder::default()
        .manage(std::sync::Mutex::new(SimSession::new()))
        .invoke_handler(tauri::generate_handler![ping_device, app_version])
        .run(tauri::generate_context!())
        .expect("tauri app runs");
}
