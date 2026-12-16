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

/// Read one setting by address (cmd 0x93 SettingQuery; evidence k0).
#[tauri::command]
async fn read_setting(state: tauri::State<'_, AppState>, address: u8) -> Result<u8, String> {
    let session = state.session.read().await.clone();
    let event = session
        .request(hl_app_core::Command::ReadSetting { address })
        .await
        .map_err(|e| e.to_string())?;
    match event {
        SessionEvent::FrameExchange {
            reply: hl_protocol::response::Reply::SettingValue { value },
            ..
        } => value.first().copied().ok_or_else(|| "empty setting".into()),
        // Other reply forms carry no setting payload.
        SessionEvent::FrameExchange { .. } | SessionEvent::SettingChanged { .. } => Ok(0),
    }
}

/// Write one setting (cmd 0xB0 EditorOp, the evidenced write form:
/// the pair (address, value); the reference's b1.A stores the second
/// byte as the op mode).
#[tauri::command]
async fn write_setting(
    state: tauri::State<'_, AppState>,
    address: u8,
    value: u8,
) -> Result<u8, String> {
    let session = state.session.read().await.clone();
    let event = session
        .request(hl_app_core::Command::EditorOp {
            param: address,
            mode: value,
        })
        .await
        .map_err(|e| e.to_string())?;
    match event {
        SessionEvent::SettingChanged { value, .. } => Ok(value),
        SessionEvent::FrameExchange { .. } => Ok(value),
    }
}

/// Run the full layout round-trip on the connected session: load
/// the layout (the trigger-192 phase chain), build the complete
/// upload flow (the `b1.f1` port), and drive every step. Returns
/// `(steps, acked)`.
#[tauri::command]
async fn upload_layout_round_trip(
    state: tauri::State<'_, AppState>,
) -> Result<UploadRoundTripDto, String> {
    let session = state.session.read().await.clone();
    let layout = hl_app_core::editor::load_all(&session)
        .await
        .map_err(|e| e.to_string())?;
    let flow = hl_app_core::editor::upload_flow(&layout, 2, None);
    let steps = flow.len();
    let mut acked = 0usize;
    for step in &flow {
        match step {
            hl_app_core::editor::UploadStep::Plain(cmd) => {
                if session.request(cmd.clone()).await.is_ok() {
                    acked += 1;
                }
            }
            hl_app_core::editor::UploadStep::Ext(ext) => {
                if session.request_ext(ext.clone()).await.is_ok() {
                    acked += 1;
                }
            }
        }
    }
    Ok(UploadRoundTripDto {
        steps,
        acked,
        buttons: layout.buttons.len(),
        macros: layout.macro_slots.len(),
    })
}

/// Result of the layout round-trip demo.
#[derive(serde::Serialize)]
struct UploadRoundTripDto {
    /// Steps in the built upload flow.
    steps: usize,
    /// Steps the device acked.
    acked: usize,
    /// Loaded button count.
    buttons: usize,
    /// Loaded macro slots.
    macros: usize,
}

/// Read the device name (cmd 0x90 NameQuery; evidence F0).
#[tauri::command]
async fn read_device_name(state: tauri::State<'_, AppState>) -> Result<String, String> {
    let session = state.session.read().await.clone();
    let event = session
        .request(hl_app_core::Command::ReadName { expect_len: 13 })
        .await
        .map_err(|e| e.to_string())?;
    match event {
        SessionEvent::FrameExchange {
            reply: hl_protocol::response::Reply::DeviceName { name },
            ..
        } => Ok(name),
        _ => Ok(String::new()),
    }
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
    // Pin the runtime: a `let`-bound generate_handler cannot infer it.
    let builder = tauri::Builder::<tauri::Wry>::default();
    let builder = builder.setup(|app| {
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
    });
    // cfg attributes do not expand inside generate_handler!; select the
    // full (ble) or demo-only handler list on the typed builder.
    #[cfg(feature = "ble")]
    let builder = builder.invoke_handler(tauri::generate_handler![
        ping_device,
        frame_log,
        button_state,
        app_version,
        enable_demo,
        list_devices,
        connect_device,
        read_setting,
        write_setting,
        read_device_name,
        upload_layout_round_trip
    ]);
    #[cfg(not(feature = "ble"))]
    let builder = builder.invoke_handler(tauri::generate_handler![
        ping_device,
        frame_log,
        button_state,
        app_version,
        enable_demo,
        read_setting,
        write_setting,
        read_device_name,
        upload_layout_round_trip
    ]);
    builder
        .run(tauri::generate_context!())
        .expect("tauri app runs");
}
