//! Hyperlink desktop app (Tauri 2 shell).
//!
//! Commands are thin: validate → call `hl-app-core` → map errors
//! (project §6.2). No hardware I/O lives here. Real BLE connectivity
//! is the primary path (the `ble` feature is on by default; the
//! shipping installer always carries it); the device simulator is an
//! explicit, labelled demo mode — nothing pretends to be hardware.

use std::collections::VecDeque;
use std::io::Write as _;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};

use hl_app_core::{Command, FrameLogEntry, Session, SessionEvent, SimLink};
use serde::Serialize;
use tauri::Manager;
use tokio::sync::RwLock;

/// Append one line to a log file, best-effort (never panics).
fn append_log(path: &std::path::Path, line: &str) {
    let Some(parent) = path.parent() else { return };
    if std::fs::create_dir_all(parent).is_err() {
        return;
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = writeln!(f, "[{ts}] {line}");
    }
}

/// The app log directory: config dir / `logs`.
fn log_dir_of(app: &tauri::AppHandle) -> Option<std::path::PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("logs"))
}

/// Install the panic hook: every panic is appended to
/// `{config}/logs/panic.log` and the OS temp dir, so crashes are
/// diagnosable from CI smoke runs and from user machines.
fn install_panic_hook(log_dir: Option<std::path::PathBuf>) {
    let orig = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let line = format!(
            "panic at {}: {info}",
            std::thread::current().name().unwrap_or("?")
        );
        if let Some(d) = &log_dir {
            append_log(&d.join("panic.log"), &line);
        }
        append_log(&std::env::temp_dir().join("hyperlink-panic.log"), &line);
        orig(info);
    }));
}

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
    /// The last device profile read over the handshake (`0x91`).
    profile: RwLock<Option<hl_protocol::DeviceProfile>>,
    /// Whether `session` is the labelled demo simulator.
    demo: RwLock<bool>,
    /// Cloud-layout cache: one browse serves every panel query.
    cloud_cache: RwLock<Option<hl_cloud::ShareList>>,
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
            profile: RwLock::new(None),
            demo: RwLock::new(true),
            cloud_cache: RwLock::new(None),
        }
    }

    /// Spawn the inspector drain task for a session's frame log.
    ///
    /// Uses `tauri::async_runtime::spawn`: it works from any thread
    /// via the global runtime handle. Bare `tokio::spawn` here panicked
    /// on the main thread during setup ("must be called from the
    /// context of a Tokio 1.x runtime") — that was the v1.0.0
    /// crash-on-open (regression test:
    /// hl-app-core/tests/startup_spawn_panic.rs).
    fn spawn_drain(&self, mut log_rx: tokio::sync::mpsc::Receiver<FrameLogEntry>) {
        let frames = Arc::clone(&self.frames);
        let buttons = Arc::clone(&self.buttons);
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

/// The loaded layout as typed records for the editor panel.
#[derive(serde::Serialize)]
struct LayoutRecordsDto {
    /// Button-map records.
    buttons: Vec<ButtonRecordDto>,
    /// 3D geometry records.
    geometry: usize,
    /// Turbo records.
    turbo: usize,
    /// Slide-screen records.
    slide_screen: usize,
    /// Macro slots with their point counts.
    macros: Vec<MacroSlotDto>,
    /// Press-gun records.
    press_gun: usize,
}

/// One button record's summary.
#[derive(serde::Serialize)]
struct ButtonRecordDto {
    /// Button index.
    index: u8,
    /// The mapped key value (the first payload byte).
    key: u8,
    /// The full record bytes, hex.
    hex: String,
}

/// One macro slot's summary.
#[derive(serde::Serialize)]
struct MacroSlotDto {
    /// Slot index.
    slot: u8,
    /// Touch-point count.
    points: usize,
}

/// Load the device layout and return the records for the editor
/// surface (the trigger-192 phase chain over the live session).
#[tauri::command]
async fn load_layout_records(
    state: tauri::State<'_, AppState>,
) -> Result<LayoutRecordsDto, String> {
    let session = state.session.read().await.clone();
    let layout = hl_app_core::editor::load_all(&session)
        .await
        .map_err(|e| e.to_string())?;
    Ok(LayoutRecordsDto {
        buttons: layout
            .buttons
            .iter()
            .enumerate()
            .map(|(i, b)| ButtonRecordDto {
                index: u8::try_from(i).unwrap_or(0),
                key: b.button_one,
                hex: b
                    .encode()
                    .iter()
                    .map(|x| format!("{x:02X}"))
                    .collect::<String>(),
            })
            .collect(),
        geometry: layout.geometry.len(),
        turbo: layout.turbo.len(),
        slide_screen: layout.slide_screen.len(),
        macros: layout
            .macro_slots
            .iter()
            .map(|m| MacroSlotDto {
                slot: m.slot,
                points: m.points.len(),
            })
            .collect(),
        press_gun: layout.press_gun.len(),
    })
}

/// The connected device's profile, as read over the `0x91` handshake
/// (reference `b1.S0`).
#[derive(serde::Serialize)]
struct DeviceProfileDto {
    /// Vendor id (4 hex chars).
    vid: String,
    /// Product id (4 hex chars).
    pid: String,
    /// Device id (top 4 pid bits).
    device_id: u8,
    /// Display firmware version ("1.03").
    version: String,
    /// OTA query form ("0103").
    original_version: String,
    /// Model code, if the reply carried the flags byte.
    model: Option<u8>,
    /// Sensor flag, if present.
    sensor: Option<u8>,
    /// Device class, if present.
    device_class: Option<u8>,
    /// Endpoint-family selector (`is_new_2_ver`).
    is_new_2_ver: u8,
    /// Whether this is the labelled demo simulator (its profile is
    /// the catalogued JSMG pair).
    demo: bool,
}

/// Read the device profile over the handshake (`0x91` = `Command::Ping`;
/// the reply carries the identity block). Cached for the OTA panel.
#[tauri::command]
async fn read_device_profile(
    state: tauri::State<'_, AppState>,
) -> Result<DeviceProfileDto, String> {
    let session = state.session.read().await.clone();
    let event = session
        .request(Command::Ping)
        .await
        .map_err(|e| e.to_string())?;
    let hl_protocol::response::Reply::Handshake(profile) = event_reply(event) else {
        return Err("device did not send a profile".into());
    };
    let dto = DeviceProfileDto {
        vid: profile.vid.clone(),
        pid: profile.pid.clone(),
        device_id: profile.device_id,
        version: profile.version.clone(),
        original_version: profile.original_version.clone(),
        model: profile.model,
        sensor: profile.sensor,
        device_class: profile.device_class,
        is_new_2_ver: profile.is_new_2_ver,
        demo: *state.demo.read().await,
    };
    *state.profile.write().await = Some(profile);
    Ok(dto)
}

/// Extract the reply payload of a session event.
fn event_reply(event: SessionEvent) -> hl_protocol::response::Reply {
    match event {
        SessionEvent::FrameExchange { reply, .. } => reply,
        SessionEvent::SettingChanged { .. } => {
            hl_protocol::response::Reply::Generic { request_cmd: 0 }
        }
    }
}

/// The OTA check result for the firmware panel.
#[derive(serde::Serialize)]
struct OtaCheckDto {
    /// Whether a newer firmware exists.
    update_available: bool,
    /// The catalogue entry, if the service has one for the device.
    product: Option<String>,
    /// Latest firmware version, if any.
    version: Option<String>,
    /// The device's current firmware version.
    current_version: Option<String>,
    /// The device's vid, if a profile was read.
    vid: Option<String>,
    /// The device's pid, if a profile was read.
    pid: Option<String>,
    /// The firmware size hint from the display name, if present.
    file_name: Option<String>,
    /// The catalogue entry's MD5 (`mdf`).
    mdf: Option<String>,
    /// Human-readable status.
    status: String,
}

/// Compare dotted firmware versions ("1.11" < "2.25"); None when
/// unparseable.
fn version_tuple(v: &str) -> Option<Vec<u64>> {
    v.split('.').map(|p| p.trim().parse::<u64>().ok()).collect()
}

/// Check the vendor OTA service for a firmware update (GET
/// `g/admin/version` with the device profile's vid/pid/original
/// version when read; falls back to the known JSMG profile).
#[tauri::command]
async fn ota_check(state: tauri::State<'_, AppState>) -> Result<OtaCheckDto, String> {
    let profile = state.profile.read().await.clone();
    let (vid, pid, current, original) = match &profile {
        Some(p) => (
            p.vid.clone(),
            p.pid.clone(),
            p.version.clone(),
            p.original_version.clone(),
        ),
        None => (
            "1001".to_owned(),
            "1001".to_owned(),
            "1.00".to_owned(),
            "0100".to_owned(),
        ),
    };
    let client = hl_cloud::CloudClient::new().map_err(|e| e.to_string())?;
    let query = hl_cloud::OtaVersionQuery {
        vid: vid.clone(),
        pid: pid.clone(),
        version: original,
        ip: "127.0.0.1".to_owned(),
        mac: "00:00:00:00:00:00".to_owned(),
        time: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs().to_string())
            .unwrap_or_else(|_| "0".to_owned()),
        phone: "hyperlink".to_owned(),
    };
    match client.ota_version(&query).await {
        Ok(entry) => {
            let newer = match (version_tuple(&entry.version), version_tuple(&current)) {
                (Some(catalog), Some(cur)) => catalog > cur,
                _ => true,
            };
            Ok(OtaCheckDto {
                update_available: !entry.download_url.is_empty() && newer,
                product: (Some(entry.product_name.clone())).filter(|p| !p.is_empty()),
                version: Some(entry.version.clone()).filter(|v| !v.is_empty()),
                current_version: Some(current),
                vid: Some(vid),
                pid: Some(pid),
                file_name: Some(entry.file_display_name.clone()).filter(|f| !f.is_empty()),
                mdf: Some(entry.mdf.clone()).filter(|m| !m.is_empty()),
                status: "ok".to_owned(),
            })
        }
        Err(hl_cloud::CloudError::Transport(_)) => Ok(OtaCheckDto {
            update_available: false,
            product: None,
            version: None,
            current_version: Some(current),
            vid: Some(vid),
            pid: Some(pid),
            file_name: None,
            mdf: None,
            status: "network unreachable".to_owned(),
        }),
        Err(e) => Ok(OtaCheckDto {
            update_available: false,
            product: None,
            version: None,
            current_version: Some(current),
            vid: Some(vid),
            pid: Some(pid),
            file_name: None,
            mdf: None,
            status: e.to_string(),
        }),
    }
}

/// Latest app release from the vendor service (GET
/// `g/admin/app_version?t=…&version=0&lang=…`; the reference calls it
/// with `t=android` and the app's version code).
#[derive(serde::Serialize)]
struct AppUpdateDto {
    /// Product name (e.g. "Android").
    product: String,
    /// Latest version name.
    version_name: String,
    /// Version code.
    version_code: String,
    /// Update description.
    description: String,
    /// Whether an update exists at all (a miss returns empty data).
    found: bool,
}

#[tauri::command]
async fn app_update_check(lang: String) -> Result<AppUpdateDto, String> {
    let client = hl_cloud::CloudClient::new().map_err(|e| e.to_string())?;
    let v = client
        .app_version("android", 0, &lang)
        .await
        .map_err(|e| e.to_string())?;
    Ok(AppUpdateDto {
        found: !v.download_url.is_empty(),
        product: v.product_name,
        version_name: v.version_name,
        version_code: v.version_code,
        description: v.description,
    })
}

/// One row of the cloud-layout browser.
#[derive(serde::Serialize)]
struct CloudRowDto {
    /// Entry id.
    id: i64,
    /// Game name.
    game_name: String,
    /// English game name.
    game_name_en: String,
    /// Share code (import identifier).
    share_code: String,
    /// Firmware version the layout targets.
    version: String,
    /// Vendor id.
    vid: String,
    /// Product id.
    pid: String,
    /// Size in MB ("2.27").
    size: String,
    /// Language.
    lang: String,
}

/// Browse the public cloud-layout catalogue (one network browse is
/// cached; searches filter the cached list). With a device profile
/// the browse filters to that device's vid/pid (the reference sends
/// the profile's fields), otherwise it lists everything public.
#[tauri::command]
async fn browse_cloud_layouts(
    state: tauri::State<'_, AppState>,
    search: String,
    limit: u32,
) -> Result<Vec<CloudRowDto>, String> {
    let cached = state.cloud_cache.read().await.clone();
    let list = match cached {
        Some(list) => list,
        None => {
            let profile = state.profile.read().await.clone();
            let query = hl_cloud::ShareBrowseQuery {
                is_public: true,
                vid: profile.as_ref().map(|p| p.vid.clone()),
                pid: profile.as_ref().map(|p| p.pid.clone()),
                vc: profile.as_ref().map(|p| p.version.clone()),
                phone_size: None,
                phone_lang: None,
            };
            let client = hl_cloud::CloudClient::new().map_err(|e| e.to_string())?;
            let list = client
                .browse_shared_layouts(hl_cloud::Family::ZhiLian, &query)
                .await
                .map_err(|e| e.to_string())?;
            *state.cloud_cache.write().await = Some(list.clone());
            list
        }
    };
    let needle = search.to_lowercase();
    let take = usize::try_from(limit).unwrap_or(50).clamp(1, 500);
    let rows = list
        .data
        .iter()
        .filter(|e| {
            needle.is_empty()
                || e.game_name.to_lowercase().contains(&needle)
                || e.game_name_en.to_lowercase().contains(&needle)
                || e.share_code.to_lowercase().contains(&needle)
        })
        .take(take)
        .map(|e| CloudRowDto {
            id: e.id,
            game_name: e.game_name.clone(),
            game_name_en: e.game_name_en.clone(),
            share_code: e.share_code.clone(),
            version: e.version.clone(),
            vid: e.vid.clone(),
            pid: e.pid.clone(),
            size: e.size.clone(),
            lang: e.lang.clone(),
        })
        .collect();
    Ok(rows)
}

/// A fetched cloud layout: the parsed `data.txt` plus its images.
#[derive(serde::Serialize)]
struct CloudBundleDto {
    /// Layout name.
    name: String,
    /// The marker string (background reference).
    resolution: String,
    /// Button-map chunk count (each 20-byte chunk = 3 records).
    button_chunks: usize,
    /// 3D-geometry chunk count.
    geometry_chunks: usize,
    /// Turbo chunk count.
    turbo_chunks: usize,
    /// Slide-screen chunk count.
    slide_chunks: usize,
    /// Macro slots.
    macro_slots: usize,
    /// Press-gun byte stream length.
    press_gun_bytes: usize,
    /// The background image (PNG, base64) — `None` when absent.
    background: Option<String>,
    /// MD5 of the zip (verified on download).
    mdf: String,
}

/// Download a cloud layout by entry id (from the browser cache),
/// verify its MD5, unzip it with the share password, and return the
/// parsed records.
#[tauri::command]
async fn fetch_cloud_layout(
    state: tauri::State<'_, AppState>,
    id: i64,
) -> Result<CloudBundleDto, String> {
    let cached = state.cloud_cache.read().await.clone();
    let list = cached.ok_or_else(|| "browse the catalogue first".to_string())?;
    let entry = list
        .data
        .iter()
        .find(|e| e.id == id)
        .ok_or_else(|| format!("entry {id} not in the cache"))?
        .clone();
    let client = hl_cloud::CloudClient::new().map_err(|e| e.to_string())?;
    let zip = client
        .download_share(&entry)
        .await
        .map_err(|e| e.to_string())?;
    let bundle = hl_cloud::CloudClient::unzip_share(&zip).map_err(|e| e.to_string())?;
    Ok(CloudBundleDto {
        name: entry.game_name.clone(),
        resolution: bundle.share.resolution.clone(),
        button_chunks: bundle.share.locations.len(),
        geometry_chunks: bundle.share.locations_3d.len(),
        turbo_chunks: bundle.share.turbo_data.len(),
        slide_chunks: bundle.share.sliding_screen_data.len(),
        macro_slots: bundle.share.macro_data.len(),
        press_gun_bytes: bundle.share.pressure_gun_data.len(),
        background: (!bundle.background_png.is_empty()).then(|| {
            use base64::Engine as _;
            base64::engine::general_purpose::STANDARD.encode(&bundle.background_png)
        }),
        mdf: entry.mdf,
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
fn app_version(app: tauri::AppHandle) -> String {
    // First IPC from the frontend at mount: the whole stack (window,
    // webview, JS, IPC) is alive when this lands in the log.
    if let Some(d) = log_dir_of(&app) {
        append_log(&d.join("startup.log"), "frontend mounted (app_version)");
    }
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
    *state.demo.write().await = true;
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
    *state.demo.write().await = false;
    Ok(format!("connected to {id}"))
}

/// Run the desktop app (window, state, command handlers).
pub fn run() {
    // Early hook (temp dir only): even a panic before setup is logged.
    install_panic_hook(None);
    // Pin the runtime: a `let`-bound generate_handler cannot infer it.
    let builder = tauri::Builder::<tauri::Wry>::default();
    let builder = builder.setup(|app| {
        let log_dir = log_dir_of(&app.handle());
        install_panic_hook(log_dir.clone());
        if let Some(d) = &log_dir {
            append_log(
                &d.join("startup.log"),
                &format!("setup: begin v{}", env!("CARGO_PKG_VERSION")),
            );
        }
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
        if let Some(d) = &log_dir {
            append_log(&d.join("startup.log"), "setup: done (demo session live)");
        }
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
        upload_layout_round_trip,
        load_layout_records,
        read_device_profile,
        ota_check,
        app_update_check,
        browse_cloud_layouts,
        fetch_cloud_layout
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
        upload_layout_round_trip,
        load_layout_records,
        read_device_profile,
        ota_check,
        app_update_check,
        browse_cloud_layouts,
        fetch_cloud_layout
    ]);
    builder
        .run(tauri::generate_context!())
        .expect("tauri app runs");
}
