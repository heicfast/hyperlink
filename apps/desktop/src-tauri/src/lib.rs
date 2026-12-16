//! Hyperlink desktop app (Tauri 2 shell).
//!
//! Commands are thin: validate → call `hl-app-core` → map errors
//! (project §6.2). No hardware I/O lives here. The app currently runs
//! against the deterministic device simulator (`SimLink`) — the real BLE
//! backend arrives with the connectivity milestone.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};

use hl_app_core::{Command, FrameLogEntry, Session, SimLink};
use serde::Serialize;

/// One inspector entry, serialized to the UI.
#[derive(Debug, Clone, Serialize)]
struct FrameLogDto {
    /// `"tx"` (app → device) or `"rx"` (device → app).
    dir: String,
    /// Command byte.
    cmd: u8,
    /// Sequence byte.
    seq: u8,
    /// Plain-form payload.
    payload: Vec<u8>,
}

impl From<FrameLogEntry> for FrameLogDto {
    fn from(e: FrameLogEntry) -> Self {
        Self {
            dir: match e.dir {
                hl_app_core::Direction::Tx => "tx".into(),
                hl_app_core::Direction::Rx => "rx".into(),
            },
            cmd: e.cmd,
            seq: e.seq,
            payload: e.payload,
        }
    }
}

/// Button-data command (device→app async frames; Spec: PROTO-0004).
const BUTTON_DATA_CMD: u8 = 0x1F;
/// Inspector ring-buffer capacity.
const FRAME_BUFFER: usize = 128;
/// Button-bitmap location inside 0x1F payloads (sim shape; see SimLink).
const BUTTON_LO: usize = 0;

/// Shared app state.
struct AppState {
    session: Session,
    frames: Arc<Mutex<VecDeque<FrameLogDto>>>,
    buttons: Arc<AtomicU16>,
}

#[tauri::command]
async fn ping_device(state: tauri::State<'_, AppState>) -> Result<String, String> {
    let event = state
        .session
        .request(Command::Ping)
        .await
        .map_err(|e| e.to_string())?;
    Ok(match event {
        hl_app_core::SessionEvent::FrameExchange {
            cmd, seq, replied, ..
        } => format!(
            "cmd 0x{cmd:02x} · seq {seq} · {}",
            if replied { "acked" } else { "silent" }
        ),
        hl_app_core::SessionEvent::SettingChanged { cmd, value } => {
            format!("setting 0x{cmd:02x} = {value}")
        }
    })
}

#[tauri::command]
fn frame_log(state: tauri::State<'_, AppState>) -> Vec<FrameLogDto> {
    // A poisoned lock means the drain task panicked; show what we have.
    let Ok(mut q) = state.frames.lock() else {
        return Vec::new();
    };
    q.drain(..).take(64).collect()
}

#[tauri::command]
fn button_state(state: tauri::State<'_, AppState>) -> u16 {
    state.buttons.load(Ordering::Relaxed)
}

#[tauri::command]
fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Run the desktop app (window, state, command handlers).
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let state = tauri::async_runtime::block_on(async {
                let session = Session::spawn(Box::new(SimLink::new()))
                    .await
                    .map_err(|e| e.to_string())?;
                let Some(log_rx) = session.subscribe_frames().await else {
                    return Err("frame log already consumed".to_string());
                };
                Ok::<AppState, String>(AppState {
                    session,
                    frames: Arc::new(Mutex::new(VecDeque::new())),
                    buttons: Arc::new(AtomicU16::new(0)),
                })
                .map(|st| (st, log_rx))
            });
            let (state, log_rx) = state
                .map_err(|e| Box::<dyn std::error::Error>::from(e) as Box<dyn std::error::Error>)?;

            // Drain the inspector feed into the shared ring buffer and
            // track the latest button bitmap.
            let frames = Arc::clone(&state.frames);
            let buttons = Arc::clone(&state.buttons);
            tauri::async_runtime::spawn(async move {
                while let Some(entry) = log_rx.recv().await {
                    if let Ok(mut q) = frames.lock() {
                        if q.len() == FRAME_BUFFER {
                            q.pop_front();
                        }
                        q.push_back(FrameLogDto::from(entry.clone()));
                    }
                    if entry.cmd == BUTTON_DATA_CMD && entry.payload.len() > BUTTON_LO + 1 {
                        let lo = u16::from(entry.payload[BUTTON_LO]);
                        let hi = u16::from(entry.payload[BUTTON_LO + 1]);
                        buttons.store(lo | (hi << 8), Ordering::Relaxed);
                    }
                }
            });

            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ping_device,
            frame_log,
            button_state,
            app_version
        ])
        .run(tauri::generate_context!())
        .expect("tauri app runs");
}
