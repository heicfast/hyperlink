//! Hyperlink desktop app (Tauri 2 shell).
//!
//! Commands are thin: validate → call `hl-app-core` → map errors
//! (project §6.2). No hardware I/O lives here. Real BLE connectivity
//! is the primary path when the `ble` feature is on (the shipping
//! build); the device simulator is an explicit, labelled demo mode —
//! nothing pretends to be hardware.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};

use hl_app_core::{Command, FrameLogEntry, Session, SessionEvent, SimLink};
use serde::Serialize;
use tauri::Manager;
use tokio::sync::RwLock;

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

/// Shared app state. The session is swappable: a real BLE device
/// replaces it via `connect_device`, the simulator via `enable_demo`.
struct AppState {
    session: RwLock<Session>,
    frames: Arc<Mutex<VecDeque<FrameLogDto>>>,
    buttons: Arc<AtomicU16>,
}

impl AppState {
    /// Demo-mode construction (no hardware): the simulator session.
    async fn demo() -> Result<Self, String> {
        let session = Session::spawn(Box::new(SimLink::new()))
            .await
            .map_err(|e| e.to_string())?;
        Ok(Self::with_session(session))
    }

    fn with_session(session: Session) -> Self {
        Self {
            session: RwLock::new(session),
            frames: Arc::new(Mutex::new(VecDeque::new())),
            buttons: Arc::new(AtomicU16::new(0)),
        }
    }

    /// Spawn the inspector drain task for a session's frame log.
    fn spawn_drain(&self, mut log_rx: tokio::sync::mpsc::Receiver<FrameLogEntry>) {
        let frames = Arc::clone(&self.frames);
        let buttons = Arc::clone(&self.buttons);
        tokio::spawn(async move {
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
    }
}

#[tauri::command]
async fn ping_device(state: tauri::State<'_, AppState>) -> Result<String, String> {
    let session = state.session.read().await.clone();
    let event = session
        .request(Command::Ping)
        .await
        .map_err(|e| e.to_string())?;
    Ok(match event {
        SessionEvent::FrameExchange {
            cmd, seq, replied, ..
        } => format!(
            "cmd 0x{cmd:02x} · seq {seq} · {}",
            if replied { "acked" } else { "silent" }
        ),
        SessionEvent::SettingChanged { cmd, value } => {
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

/// Enable the labelled demo simulator (no hardware involved).
#[tauri::command]
async fn enable_demo(app: tauri::AppHandle) -> Result<String, String> {
    let state = app.state::<AppState>();
    let session = Session::spawn(Box::new(SimLink::new()))
        .await
        .map_err(|e| e.to_string())?;
    let Some(log_rx) = session.subscribe_frames().await else {
        return Err("frame log already consumed".into());
    };
    state.spawn_drain(log_rx);
    *state.session.write().await = session;
    Ok("demo simulator active (labelled, no hardware)".into())
}

/// Discover real devices (only with the `ble` feature).
#[cfg(feature = "ble")]
#[tauri::command]
async fn list_devices() -> Result<Vec<DeviceDto>, String> {
    use hl_transport::Transport as _;
    let mut central = hl_transport::BleCentral::open()
        .await
        .map_err(|e| e.to_string())?;
    central.start_scan().await.map_err(|e| e.to_string())?;
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    let found = central.discovered().await.map_err(|e| e.to_string())?;
    Ok(found
        .into_iter()
        .filter(|a| a.has_command_service)
        .map(|a| DeviceDto {
            id: a.id,
            name: a.name.unwrap_or_default(),
            rssi: a.rssi,
        })
        .collect())
}

/// A discovered device row.
#[cfg(feature = "ble")]
#[derive(Serialize)]
struct DeviceDto {
    id: String,
    name: String,
    rssi: Option<i8>,
}

/// Connect to a real device by id (only with the `ble` feature).
#[cfg(feature = "ble")]
#[tauri::command]
async fn connect_device(app: tauri::AppHandle, id: String) -> Result<String, String> {
    use hl_transport::Transport as _;
    let state = app.state::<AppState>();
    let mut central = hl_transport::BleCentral::open()
        .await
        .map_err(|e| e.to_string())?;
    let link = central.connect(&id).await.map_err(|e| e.to_string())?;
    let session = Session::spawn(link).await.map_err(|e| e.to_string())?;
    let Some(log_rx) = session.subscribe_frames().await else {
        return Err("frame log already consumed".into());
    };
    state.spawn_drain(log_rx);
    *state.session.write().await = session;
    Ok(format!("connected to {id}"))
}

/// Run the desktop app (window, state, command handlers).
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let state = tauri::async_runtime::block_on(async {
                let session = AppState::demo().await?;
                Ok::<AppState, String>(session)
            });
            let state = state
                .map_err(|e| Box::<dyn std::error::Error>::from(e) as Box<dyn std::error::Error>)?;
            let demo_log = tauri::async_runtime::block_on(async {
                state
                    .session
                    .read()
                    .await
                    .subscribe_frames()
                    .await
                    .ok_or_else(|| "frame log already consumed".to_string())
            });
            let log_rx = demo_log
                .map_err(|e| Box::<dyn std::error::Error>::from(e) as Box<dyn std::error::Error>)?;
            state.spawn_drain(log_rx);
            app.manage(state);
            Ok(())
        })
        .invoke_handler({
            // cfg attributes do not expand inside generate_handler!;
            // select the full (ble) or demo-only handler list.
            #[cfg(feature = "ble")]
            let handlers = tauri::generate_handler![
                ping_device,
                frame_log,
                button_state,
                app_version,
                enable_demo,
                list_devices,
                connect_device
            ];
            #[cfg(not(feature = "ble"))]
            let handlers = tauri::generate_handler![
                ping_device,
                frame_log,
                button_state,
                app_version,
                enable_demo
            ];
            handlers
        })
        .run(tauri::generate_context!())
        .expect("tauri app runs");
}
