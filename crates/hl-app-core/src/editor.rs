//! CK editor load orchestration (Spec: PROTO-0004 read flows).
//!
//! The reference loads a layout in phases (evidence: `b1.H0`/`G0`/
//! `y0`/`J0`/`I0` and the `SetActivity`/`FloatActivity` entry
//! `b1.L().V(192)`): each phase is opened by a *phase trigger* — the
//! command with parameter `192` (`0xC0`) — whose reply carries the
//! record count; the flow then reads the records in fixed-size
//! batches; the last record completes the phase and the flow opens
//! the next one.
//!
//! Phase chain (legacy, `is_new_2_ver == 0`; evidence `E0`):
//!
//! 1. `0x98(192)` → count N; `0x98(0), 0x98(3), …` — three 5-byte
//!    button records per request.
//! 2. `0x9A(192)` → count S; `0x9A(0…S-1)` — one 8-byte 3D record per
//!    request (first byte = `128 + index`).
//! 3. `0xA5(192)` → count; `0xA5(0), 0xA5(5), …` — five 3-byte turbo
//!    records per request.
//! 4. `0xA6(192)` → count; `0xA6(0…)` — one 8-byte slide-screen
//!    record per request.
//! 5. `0xA7(192)` → 9-byte macro enumeration header; per-slot macro
//!    data follows.
//!
//! New-2-ver devices branch from the button map straight into the
//! turbo phase (`E0` sends the `0xA5` trigger instead; evidence
//! `a0(192)` vs `U(192)`).

use hl_mapping::ck_layout::{
    Button3DRecord, ButtonRecord, MacroHeader, MacroPoint, PressGunRecord, SlideScreenRecord,
    TurboRecord,
};
use hl_protocol::command::Command;
use hl_protocol::response::{
    ButtonMapForm, LayoutForm, MacroForm, Reply, SlideScreenForm, TurboForm,
};

use crate::session::Session;
use crate::{CoreError, SessionEvent};

/// The phase-trigger parameter (reference `V(192)`/`U(192)`/`Y(192)`/
/// `X(192)`; `0xC0`).
pub const PHASE_TRIGGER: u8 = 192;

/// Batch size of button-map reads (`H0` reads three records per
/// offset request).
const BUTTON_MAP_BATCH: u8 = 3;
/// Batch size of turbo reads (`y0` reads five records per request).
const TURBO_BATCH: u8 = 5;

/// The full layout data loaded from a device.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EditorLayout {
    /// Mapped buttons (cmd `0x98`).
    pub buttons: Vec<ButtonRecord>,
    /// Per-button 3D geometry (cmd `0x9A`).
    pub geometry: Vec<Button3DRecord>,
    /// Per-button turbo settings (cmd `0xA5`).
    pub turbo: Vec<TurboRecord>,
    /// Slide-screen records (cmd `0xA6`).
    pub slide_screen: Vec<SlideScreenRecord>,
    /// Macro slots enumerated by the `0xA7` header, each with its
    /// loaded touch points.
    pub macro_slots: Vec<MacroSlot>,
    /// Press-gun records (cmd `0x24` upload family, evidence
    /// `getPressGunData`/builders `u0`/`x0`; not part of the load
    /// flow's phase chain).
    pub press_gun: Vec<PressGunRecord>,
}

/// One macro slot with its loaded points (cmd `0xA7`; the header's
/// (slot, flag) pairs enumerate which slots exist — a distinct
/// structure from the 13-byte per-button macro header on the upload
/// path).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MacroSlot {
    /// Macro slot index.
    pub slot: u8,
    /// Touch points (5-byte records: wait/duration + 12-bit coords).
    pub points: Vec<MacroPoint>,
    /// The 13-byte macro header (evidence `getMacroData0to13`), if
    /// it was loaded; uploads synthesise one from the points when
    /// absent.
    pub header: Option<MacroHeader>,
}

impl MacroSlot {
    /// The 13-byte macro header for upload: the loaded header or a
    /// synthesised one (has-macro flag + slot index, first point's
    /// times).
    fn header_bytes(&self) -> [u8; 13] {
        match &self.header {
            Some(h) => {
                let (w, d) = self
                    .points
                    .first()
                    .map_or((0, 0), |p| (p.wait_time, p.duration_time));
                h.encode(w, d)
            }
            None => MacroHeader {
                index: self.slot & 0x1F,
                has_macro: true,
                repeat: false,
                synchronization: false,
                points: Vec::new(),
            }
            .encode(
                self.points.first().map_or(0, |p| p.wait_time),
                self.points.first().map_or(0, |p| p.duration_time),
            ),
        }
    }
}

/// Load the button-map phase (evidence `V(192)` entry + `H0`).
///
/// # Errors
/// [`CoreError`] from the session on transport/timeout failures, or
/// `CoreError::Protocol` when the device answers a phase with an
/// unexpected reply form.
pub async fn load_button_map(session: &Session) -> Result<Vec<ButtonRecord>, CoreError> {
    let count = match session
        .request(Command::ReadButtonMap {
            offset: PHASE_TRIGGER,
        })
        .await?
    {
        SessionEvent::FrameExchange {
            reply:
                Reply::ButtonMapRead {
                    form: ButtonMapForm::Count(n),
                },
            ..
        } => n,
        ev => return unexpected(0x98, &ev),
    };
    let mut records = Vec::new();
    let mut offset: u8 = 0;
    while offset < count {
        match session.request(Command::ReadButtonMap { offset }).await? {
            SessionEvent::FrameExchange {
                reply:
                    Reply::ButtonMapRead {
                        form: ButtonMapForm::Records(batch),
                    },
                ..
            } => {
                for b in &batch {
                    let rec =
                        ButtonRecord::decode(b).map_err(|e| CoreError::Protocol(e.to_string()))?;
                    records.push(rec);
                }
            }
            ev => return unexpected(0x98, &ev),
        }
        offset = offset.saturating_add(BUTTON_MAP_BATCH);
    }
    Ok(records)
}

/// Load the 3D geometry phase (evidence `U(192)` + `G0`/`C0`).
///
/// # Errors
/// As [`load_button_map`].
pub async fn load_geometry(session: &Session) -> Result<Vec<Button3DRecord>, CoreError> {
    let count = match session
        .request(Command::ReadLayout {
            index: PHASE_TRIGGER,
        })
        .await?
    {
        SessionEvent::FrameExchange {
            reply: Reply::LayoutRead {
                form: LayoutForm::Count(n),
            },
            ..
        } => n,
        ev => return unexpected(0x9A, &ev),
    };
    let mut records = Vec::new();
    for index in 0..count {
        match session.request(Command::ReadLayout { index }).await? {
            SessionEvent::FrameExchange {
                reply:
                    Reply::LayoutRead {
                        form: LayoutForm::Button3D { button, data },
                    },
                ..
            } => {
                // Re-form the wire record (first byte 128 + button) and
                // decode it through the typed model.
                let mut bytes = Vec::with_capacity(data.len() + 1);
                bytes.push(button.wrapping_add(128));
                bytes.extend_from_slice(&data);
                let rec = Button3DRecord::decode(&bytes)
                    .map_err(|e| CoreError::Protocol(e.to_string()))?;
                records.push(rec);
            }
            ev => return unexpected(0x9A, &ev),
        }
    }
    Ok(records)
}

/// Load the turbo phase (evidence `a0(192)`/`y0`/`R0`).
///
/// # Errors
/// As [`load_button_map`].
pub async fn load_turbo(session: &Session) -> Result<Vec<TurboRecord>, CoreError> {
    let count = match session
        .request(Command::ReadTurbo {
            index: PHASE_TRIGGER,
        })
        .await?
    {
        SessionEvent::FrameExchange {
            reply: Reply::TurboRead {
                form: TurboForm::Count(n),
            },
            ..
        } => n,
        ev => return unexpected(0xA5, &ev),
    };
    let mut records = Vec::new();
    let mut index: u8 = 0;
    while index < count {
        let reply = match session.request(Command::ReadTurbo { index }).await? {
            SessionEvent::FrameExchange {
                reply:
                    Reply::TurboRead {
                        form: TurboForm::Data { button, data },
                    },
                ..
            } => {
                let mut bytes = Vec::with_capacity(data.len() + 1);
                bytes.push(button.wrapping_add(128));
                bytes.extend_from_slice(&data);
                bytes
            }
            ev => return unexpected(0xA5, &ev),
        };
        // Turbo records are 3 bytes each, five per request.
        for chunk in reply.as_chunks::<3>().0 {
            if let Ok(rec) = TurboRecord::decode(chunk) {
                records.push(rec);
            }
        }
        index = index.saturating_add(TURBO_BATCH);
    }
    Ok(records)
}

/// Load the slide-screen phase (evidence `Z(i)`/`J0`/`Q0`).
///
/// # Errors
/// As [`load_button_map`].
pub async fn load_slide_screen(session: &Session) -> Result<Vec<SlideScreenRecord>, CoreError> {
    let count = match session
        .request(Command::ReadSlideScreen {
            index: PHASE_TRIGGER,
        })
        .await?
    {
        SessionEvent::FrameExchange {
            reply:
                Reply::SlideScreenRead {
                    form: SlideScreenForm::Count(n),
                },
            ..
        } => n,
        ev => return unexpected(0xA6, &ev),
    };
    let mut records = Vec::new();
    for index in 0..count {
        let reply = match session.request(Command::ReadSlideScreen { index }).await? {
            SessionEvent::FrameExchange {
                reply:
                    Reply::SlideScreenRead {
                        form: SlideScreenForm::Data { button, data },
                    },
                ..
            } => {
                let mut bytes = Vec::with_capacity(data.len() + 1);
                bytes.push(button & 0x1F);
                bytes.extend_from_slice(&data);
                bytes
            }
            ev => return unexpected(0xA6, &ev),
        };
        let rec =
            SlideScreenRecord::decode(&reply).map_err(|e| CoreError::Protocol(e.to_string()))?;
        records.push(rec);
    }
    Ok(records)
}

/// Load the macro phase: slot enumeration header plus per-slot touch
/// points (evidence `I0`/`K0`).
///
/// # Errors
/// As [`load_button_map`].
pub async fn load_macros(session: &Session) -> Result<Vec<MacroSlot>, CoreError> {
    let entries = match session
        .request(Command::ReadMacro {
            slot: PHASE_TRIGGER,
            second: None,
        })
        .await?
    {
        SessionEvent::FrameExchange {
            reply:
                Reply::MacroRead {
                    form: MacroForm::Header { entries, .. },
                },
            ..
        } => entries,
        ev => return unexpected(0xA7, &ev),
    };
    let mut slots = Vec::new();
    for entry in &entries {
        if !entry.flag {
            continue;
        }
        let reply = match session
            .request(Command::ReadMacro {
                slot: entry.slot,
                second: None,
            })
            .await?
        {
            SessionEvent::FrameExchange {
                reply:
                    Reply::MacroRead {
                        form: MacroForm::Data { slot, data },
                    },
                ..
            } => {
                let mut bytes = Vec::with_capacity(data.len() + 1);
                bytes.push(slot & 0x1F);
                bytes.extend_from_slice(&data);
                bytes
            }
            ev => return unexpected(0xA7, &ev),
        };
        let mut points = Vec::new();
        for chunk in reply.as_chunks::<5>().0 {
            if let Ok(p) = MacroPoint::decode(chunk) {
                points.push(p);
            }
        }
        slots.push(MacroSlot {
            slot: entry.slot,
            points,
            header: None,
        });
    }
    Ok(slots)
}

/// Load the full legacy chain (button map → 3D → turbo → slide →
/// macros).
///
/// # Errors
/// As [`load_button_map`].
pub async fn load_all(session: &Session) -> Result<EditorLayout, CoreError> {
    let buttons = load_button_map(session).await?;
    let geometry = load_geometry(session).await?;
    let turbo = load_turbo(session).await?;
    let slide_screen = load_slide_screen(session).await?;
    let macro_slots = load_macros(session).await?;
    Ok(EditorLayout {
        buttons,
        geometry,
        turbo,
        slide_screen,
        macro_slots,
        // The load flow's phase chain does not carry press-gun
        // records; they ride the upload family only (evidence f1's
        // arrayList4 comes from the layout model, not the reads).
        press_gun: Vec::new(),
    })
}

/// Wrap an unexpected reply form into a protocol error.
fn unexpected<T>(cmd: u8, event: &SessionEvent) -> Result<T, CoreError> {
    Err(CoreError::Protocol(format!(
        "cmd 0x{cmd:02x}: unexpected reply {event:?}"
    )))
}

/// The slide record's wire bytes.
fn slide_bytes(s: &SlideScreenRecord) -> Vec<u8> {
    s.encode().to_vec()
}

/// The press-gun upload step: one record rides `u0` (single form),
/// two ride `x0` (pair form); other counts upload nothing (evidence
/// f1 only branches on exactly 1 or 2 records).
fn press_gun_step(records: &[hl_mapping::ck_layout::PressGunRecord]) -> Option<UploadStep> {
    use hl_protocol::command::ExtCommand;
    match records {
        [a] => Some(UploadStep::Ext(ExtCommand::PressGunSingle {
            data: a.encode(),
        })),
        [a, b] => Some(UploadStep::Ext(ExtCommand::PressGunPair {
            data: {
                let mut d = [0u8; 6];
                d[..3].copy_from_slice(&a.encode());
                d[3..].copy_from_slice(&b.encode());
                d
            },
        })),
        _ => None,
    }
}

/// Concatenated wire bytes of the button records (legacy default:
/// one zero record when empty).
fn button_wire_bytes(buttons: &[ButtonRecord]) -> Vec<u8> {
    let mut out = Vec::new();
    for b in buttons {
        out.extend_from_slice(&b.encode());
    }
    if out.is_empty() {
        out.extend_from_slice(&[0; 5]);
    }
    out
}

/// Concatenated wire bytes of an arbitrary record family.
fn family_wire_bytes<R>(records: &[R], encode: impl Fn(&R) -> Vec<u8>) -> Vec<u8> {
    let mut out = Vec::new();
    for r in records {
        out.extend_from_slice(&encode(r));
    }
    out
}

/// One announce + chunk family: pushes the plain announce, then the
/// extended chunks of `per_chunk` records each (empty families with a
/// forced record still announce, e.g. the legacy button default).
fn record_family_steps(
    steps: &mut Vec<UploadStep>,
    cmd: u8,
    wire: &[u8],
    per_chunk: usize,
    announce: hl_protocol::Command,
    id6: impl Fn(usize) -> u8,
) {
    use hl_protocol::command::ExtCommand;
    if wire.is_empty() {
        return;
    }
    steps.push(UploadStep::Plain(announce));
    for (i, chunk) in wire.chunks(15).enumerate() {
        steps.push(UploadStep::Ext(ExtCommand::Bulk {
            cmd,
            id: id6(i * per_chunk),
            data: chunk.to_vec(),
        }));
    }
}

/// The macro upload block: one counts announce (builder `s0`), then
/// per slot a 13-byte header (builder `r0`, id 0) and point chunks of
/// three 5-byte records (builder `t0`, id = point offset + 1).
fn macro_steps(slots: &[MacroSlot], steps: &mut Vec<UploadStep>, id6: impl Fn(usize) -> u8) {
    use hl_protocol::command::ExtCommand;
    if slots.is_empty() {
        return;
    }
    let mut counts = [0u8; 8];
    for (count, m) in counts.iter_mut().zip(slots) {
        *count = u8::try_from(m.points.len()).unwrap_or(0);
    }
    let slot_count = u8::try_from(slots.len()).unwrap_or(0);
    steps.push(UploadStep::Ext(ExtCommand::MacroCounts {
        slots: slot_count,
        counts,
    }));
    for m in slots {
        steps.push(UploadStep::Ext(ExtCommand::MacroHeader {
            slot: m.slot,
            data: m.header_bytes(),
        }));
        let mut pts = Vec::new();
        for p in &m.points {
            pts.extend_from_slice(&p.encode());
        }
        for (i, chunk) in pts.chunks(15).enumerate() {
            steps.push(UploadStep::Ext(ExtCommand::Bulk {
                cmd: 0x27,
                id: id6(i * 3 + 1),
                data: chunk.to_vec(),
            }));
        }
    }
}

/// One step of the upload flow: a plain-frame command or an
/// extended-header chunk command.
#[derive(Debug, Clone, PartialEq)]
pub enum UploadStep {
    /// Plain-frame step (announces, start, apply).
    Plain(hl_protocol::Command),
    /// Extended-header chunk step (record batches).
    Ext(hl_protocol::command::ExtCommand),
}

/// The complete upload flow for a layout — the port of the
/// reference's `b1.f1` orchestration (evidence: the call sequence in
/// `f1`, the builder payloads `Y`/`Z`/`h0`/`w0`/`s0`/`r0`/`j0`/`t0`/
/// `V`/`X`/`u0`/`x0`/`v0`/`i0`, and the trailing apply `N`):
///
/// 1. `StartUpload` (cmd `0x17`, builder `Y`): legacy `02 04 s` or
///    the 4-byte new-device form;
/// 2. button-map announce (cmd `0x18` plain, `count+192`) then
///    chunks of three 5-byte records (cmd `0x18` ext, builder `V`,
///    id = record offset);
/// 3. turbo announce (cmd `0x25` plain) then chunks of five
///    3-byte records (builder `X`, id = record offset);
/// 4. press-gun records (builder `u0` single / `x0` pair, cmd `0x24`
///    ext, fixed 15-byte payload);
/// 5. slide-screen announce (cmd `0x26` plain) then one 8-byte
///    record per index (builder `v0`, cmd `0x26` ext);
/// 6. macro announce (builder `s0`, cmd `0x27` ext: `slots+192` +
///    per-slot point counts, id = slot count) then per slot a
///    13-byte header (builder `r0`, id 0) and point chunks of three
///    5-byte records (builder `t0`, id = point offset + 1);
/// 7. 3D announce (cmd `0x1A` plain) then one 8-byte record per
///    index (builder `i0`, cmd `0x1A` ext);
/// 8. apply (cmd `0x1E`, builder `N` — the `Leave` wire form).
///
/// Legacy devices (`is_new_2_ver == 0`, evidence SetActivity:2092)
/// get at least one button record and one zero 3D record.
#[must_use]
pub fn upload_flow(
    layout: &EditorLayout,
    version: u8,
    device_class: Option<u8>,
) -> Vec<UploadStep> {
    use UploadStep::{Ext, Plain};
    use hl_protocol::Command;
    use hl_protocol::command::ExtCommand;
    let id6 = |v: usize| u8::try_from(v.min(63)).unwrap_or(0);
    let mut steps: Vec<UploadStep> = Vec::new();
    // 1. Start (builder Y; the ModeSwitch wire form).
    steps.push(Plain(Command::ModeSwitch {
        slot: version,
        model: device_class,
    }));
    // 2-3. Button map and turbo (announce + record chunks).
    record_family_steps(
        &mut steps,
        0x18,
        &button_wire_bytes(&layout.buttons),
        3,
        Command::AnnounceButtonCount {
            count: u8::try_from(layout.buttons.len().max(1)).unwrap_or(1),
        },
        id6,
    );
    record_family_steps(
        &mut steps,
        0x25,
        &family_wire_bytes(&layout.turbo, |t| t.encode().to_vec()),
        5,
        Command::AnnounceTurboCount {
            count: u8::try_from(layout.turbo.len()).unwrap_or(0),
        },
        id6,
    );
    // 4. Press-gun: 1 → single (u0), 2 → pair (x0).
    if let Some(step) = press_gun_step(&layout.press_gun) {
        steps.push(step);
    }
    // 5. Slide-screen (announce + per-record).
    if !layout.slide_screen.is_empty() {
        steps.push(Plain(Command::AnnounceSlideCount {
            count: u8::try_from(layout.slide_screen.len()).unwrap_or(0),
        }));
        for (i, s) in layout.slide_screen.iter().enumerate() {
            steps.push(Ext(ExtCommand::Bulk {
                cmd: 0x26,
                id: id6(i),
                data: slide_bytes(s),
            }));
        }
    }
    // 6. Macros (announce + per-slot header + point chunks).
    macro_steps(&layout.macro_slots, &mut steps, id6);
    // 7. 3D geometry (announce + per-record; legacy default: one
    // zero record when empty).
    let mut geo: Vec<Vec<u8>> = layout
        .geometry
        .iter()
        .map(|g| g.encode(false).to_vec())
        .collect();
    if geo.is_empty() {
        geo.push(vec![0; 8]);
    }
    steps.push(Plain(Command::Announce3DCount {
        count: u8::try_from(geo.len()).unwrap_or(1),
    }));
    for (i, record) in geo.iter().enumerate() {
        steps.push(Ext(ExtCommand::Bulk {
            cmd: 0x1A,
            id: id6(i),
            data: record.clone(),
        }));
    }
    // 8. Apply (cmd 0x1E, builder N).
    steps.push(Plain(Command::Leave));
    steps
}

#[cfg(test)]
#[allow(clippy::panic, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::simlink::SimLink;

    #[tokio::test]
    async fn full_chain_loads_every_phase() {
        let session = Session::spawn(Box::new(SimLink::new()))
            .await
            .expect("spawn");
        let layout = load_all(&session).await.expect("full chain");
        assert!(!layout.buttons.is_empty(), "no buttons");
        assert!(!layout.geometry.is_empty(), "no geometry");
        assert!(!layout.turbo.is_empty(), "no turbo");
        assert!(!layout.slide_screen.is_empty(), "no slide_screen");
        assert!(!layout.macro_slots.is_empty(), "no macro slots");
        assert!(
            layout
                .macro_slots
                .first()
                .is_some_and(|s| !s.points.is_empty()),
            "no points"
        );
    }

    #[tokio::test]
    async fn button_map_phase_matches_sim_state() {
        let session = Session::spawn(Box::new(SimLink::new()))
            .await
            .expect("spawn");
        let buttons = load_button_map(&session).await.expect("loads");
        assert_eq!(buttons.len(), 6, "button count");
    }

    #[tokio::test]
    async fn geometry_phase_decodes_records() {
        let session = Session::spawn(Box::new(SimLink::new()))
            .await
            .expect("spawn");
        let geo = load_geometry(&session).await.expect("loads");
        assert_eq!(geo.len(), 2, "geometry count");
        assert_eq!(geo.first().map(|r| r.index), Some(0), "first index");
        assert_eq!(geo.get(1).map(|r| r.index), Some(1), "second index");
    }

    #[tokio::test]
    async fn macro_phase_loads_flagged_slots() {
        let session = Session::spawn(Box::new(SimLink::new()))
            .await
            .expect("spawn");
        let slots = load_macros(&session).await.expect("loads");
        assert_eq!(slots.len(), 1, "slot count");
        assert_eq!(slots.first().map(|s| s.slot), Some(1), "slot index");
        assert!(
            slots.first().is_some_and(|s| !s.points.is_empty()),
            "slot points"
        );
    }

    #[test]
    fn phase_trigger_is_192() {
        assert_eq!(PHASE_TRIGGER, 192, "trigger param");
    }

    /// Count upload steps matching a byte-discriminated predicate.
    fn count_ext(flow: &[UploadStep], want_cmd: u8) -> usize {
        flow.iter()
            .filter(|s| {
                matches!(
                    s,
                    UploadStep::Ext(hl_protocol::command::ExtCommand::Bulk { cmd, .. })
                    if *cmd == want_cmd
                )
            })
            .count()
    }

    #[test]
    fn upload_flow_starts_with_start_and_ends_with_apply() {
        // Round-trip from the load flow: whatever loads, uploads.
        let rt = tokio::runtime::Runtime::new().expect("rt");
        let layout = rt.block_on(async {
            let session = Session::spawn(Box::new(SimLink::new()))
                .await
                .expect("spawn");
            load_all(&session).await.expect("loads")
        });
        let flow = upload_flow(&layout, 2, None);
        // The flow starts with the upload start (cmd 0x17 plain,
        // builder Y) and ends with the apply (cmd 0x1E, Leave).
        assert!(
            matches!(
                flow.first(),
                Some(UploadStep::Plain(hl_protocol::Command::ModeSwitch { .. }))
            ),
            "flow starts with the Y start command"
        );
        assert!(
            matches!(
                flow.last(),
                Some(UploadStep::Plain(hl_protocol::Command::Leave))
            ),
            "flow ends with the apply/Leave"
        );
        // Sim state: 6 buttons -> 2 chunks of 3; 2 3D records;
        // 5 turbo records -> 1 chunk; 2 slide records; 1 macro slot
        // with 2 points -> counts announce + header + 1 point chunk.
        let announce = flow
            .iter()
            .filter(|s| {
                matches!(
                    s,
                    UploadStep::Plain(hl_protocol::Command::AnnounceButtonCount { .. })
                )
            })
            .count();
        assert_eq!(announce, 1, "one button announce");
        assert_eq!(count_ext(&flow, 0x18), 2, "6 buttons = 2 chunks of 3");
        assert_eq!(count_ext(&flow, 0x1A), 2, "one chunk per 3D record");
        assert_eq!(count_ext(&flow, 0x25), 1, "5 turbo records = 1 chunk of 5");
        assert_eq!(count_ext(&flow, 0x26), 2, "one chunk per slide record");
        let counts = flow
            .iter()
            .filter(|s| {
                matches!(
                    s,
                    UploadStep::Ext(hl_protocol::command::ExtCommand::MacroCounts { .. })
                )
            })
            .count();
        assert_eq!(counts, 1, "one macro counts announce");
        let headers = flow
            .iter()
            .filter(|s| {
                matches!(
                    s,
                    UploadStep::Ext(hl_protocol::command::ExtCommand::MacroHeader { .. })
                )
            })
            .count();
        assert_eq!(headers, 1, "one macro header per slot");
        // Announce payloads carry count+192 (6 buttons -> 198).
        for step in &flow {
            if let UploadStep::Plain(hl_protocol::Command::AnnounceButtonCount { count }) = step {
                assert_eq!(*count, 6);
            }
        }
        // Every full batch is exactly 15 bytes.
        for step in &flow {
            if let UploadStep::Ext(hl_protocol::command::ExtCommand::Bulk { cmd, data, .. }) = step
                && (*cmd == 0x18 || *cmd == 0x25)
            {
                assert_eq!(data.len(), 15, "full batch of records");
            }
        }
    }

    #[tokio::test]
    async fn upload_flow_every_step_acks_end_to_end() {
        // The sim acks every upload step: the start, every announce,
        // every chunk, and the apply — the full f1 sequence runs
        // through the session without error.
        let session = Session::spawn(Box::new(SimLink::new()))
            .await
            .expect("spawn");
        let layout = load_all(&session).await.expect("loads");
        let flow = upload_flow(&layout, 2, None);
        assert!(flow.len() > 5, "flow has real steps");
        for step in &flow {
            match step {
                UploadStep::Plain(cmd) => {
                    let ev = session.request(cmd.clone()).await.expect("plain ack");
                    assert!(
                        matches!(ev, SessionEvent::FrameExchange { replied: true, .. }),
                        "plain step {cmd:?} acked"
                    );
                }
                UploadStep::Ext(ext) => {
                    let ev = session.request_ext(ext.clone()).await.expect("ext ack");
                    assert!(
                        matches!(ev, SessionEvent::FrameExchange { replied: true, .. }),
                        "ext step {ext:?} acked"
                    );
                }
            }
        }
    }

    #[test]
    fn press_gun_steps_use_the_u0_x0_forms() {
        let layout = EditorLayout {
            buttons: vec![],
            geometry: vec![],
            turbo: vec![],
            slide_screen: vec![],
            macro_slots: vec![],
            press_gun: vec![PressGunRecord {
                index: 3,
                enabled: true,
                intensity: 7,
                frequency: 2,
            }],
        };
        let flow = upload_flow(&layout, 2, None);
        assert!(
            flow.iter().any(|s| matches!(
                s,
                UploadStep::Ext(hl_protocol::command::ExtCommand::PressGunSingle { .. })
            )),
            "single press-gun record uses the u0 form"
        );
        let mut layout2 = layout.clone();
        layout2.press_gun.push(PressGunRecord {
            index: 4,
            enabled: false,
            intensity: 0,
            frequency: 0,
        });
        let flow2 = upload_flow(&layout2, 2, None);
        assert!(
            flow2.iter().any(|s| matches!(
                s,
                UploadStep::Ext(hl_protocol::command::ExtCommand::PressGunPair { .. })
            )),
            "two press-gun records use the x0 pair form"
        );
        assert!(
            !flow2.iter().any(|s| matches!(
                s,
                UploadStep::Ext(hl_protocol::command::ExtCommand::PressGunSingle { .. })
            )),
            "no single form when a pair is sent"
        );
    }
}
