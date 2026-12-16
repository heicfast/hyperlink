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
    Button3DRecord, ButtonRecord, MacroPoint, SlideScreenRecord, TurboRecord,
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
    })
}

/// Wrap an unexpected reply form into a protocol error.
fn unexpected<T>(cmd: u8, event: &SessionEvent) -> Result<T, CoreError> {
    Err(CoreError::Protocol(format!(
        "cmd 0x{cmd:02x}: unexpected reply {event:?}"
    )))
}

/// The upload plan for a layout: the ordered extended-header frames
/// the reference builds in `util/f.a` (evidence: the batcher loops and
/// their builder call sites).
///
/// Order and batch sizes (evidence `f.a`):
/// - button map: chunks of three 5-byte records, cmd `0x18` (builder
///   `V`), id = record offset (0, 3, 6, …);
/// - 3D geometry: one 8-byte record per index, cmd `0x1A` (builder
///   `i0`), id = record index;
/// - turbo: chunks of five 3-byte records, cmd `0x25` (builder `X`),
///   id = record offset (0, 5, 10, …);
/// - slide-screen: one 8-byte record per index, cmd `0x26` (builder
///   `v0`), id = record index;
/// - macros: one 13-byte header chunk per slot (builder `W`, id from
///   offset 0), then point chunks of three 5-byte records, cmd
///   `0x27` (builder `t0`), id = point offset + 1.
#[must_use]
pub fn upload_plan(layout: &EditorLayout) -> Vec<hl_protocol::command::ExtCommand> {
    use hl_protocol::command::ExtCommand;
    let id6 = |v: usize| u8::try_from(v.min(63)).unwrap_or(0);
    let mut plan = Vec::new();
    // Button map: three 5-byte records per chunk (f.a loop 1,
    // `V(batch, i7*3)`).
    let mut encoded = Vec::new();
    for b in &layout.buttons {
        encoded.extend_from_slice(&b.encode());
    }
    for (i, chunk) in encoded.chunks(15).enumerate() {
        plan.push(ExtCommand::Bulk {
            cmd: 0x18,
            id: id6(i * 3),
            data: chunk.to_vec(),
        });
    }
    // 3D geometry: one 8-byte record per index (f.a `i0` loop).
    for (i, g) in layout.geometry.iter().enumerate() {
        plan.push(ExtCommand::Bulk {
            cmd: 0x1A,
            id: id6(i),
            data: g.encode(false).to_vec(),
        });
    }
    // Turbo: five 3-byte records per chunk (f.a loop 2, `X(batch,
    // i11*5)`).
    let mut turbo = Vec::new();
    for t in &layout.turbo {
        turbo.extend_from_slice(&t.encode());
    }
    for (i, chunk) in turbo.chunks(15).enumerate() {
        plan.push(ExtCommand::Bulk {
            cmd: 0x25,
            id: id6(i * 5),
            data: chunk.to_vec(),
        });
    }
    // Slide-screen: one 8-byte record per index (f.a `v0` loop).
    for (i, s) in layout.slide_screen.iter().enumerate() {
        plan.push(ExtCommand::Bulk {
            cmd: 0x26,
            id: id6(i),
            data: s.encode().to_vec(),
        });
    }
    // Macros: per slot a 13-byte header chunk (builder `W`, id 0) then
    // point chunks of three 5-byte records (builder `t0`, id =
    // point offset + 1 per f.a's `t0(i22, batch)` with i22 =
    // i20*3 + 1).
    for m in &layout.macro_slots {
        let mut header = [0u8; 13];
        header[0] = 0x80 | (m.slot & 0x1F); // has-macro flag + slot
        plan.push(ExtCommand::Bulk {
            cmd: 0x27,
            id: 0,
            data: header.to_vec(),
        });
        let mut pts = Vec::new();
        for pt in &m.points {
            pts.extend_from_slice(&pt.encode());
        }
        for (i, chunk) in pts.chunks(15).enumerate() {
            plan.push(ExtCommand::Bulk {
                cmd: 0x27,
                id: id6(i * 3 + 1),
                data: chunk.to_vec(),
            });
        }
    }
    plan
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

    #[test]
    fn upload_plan_batches_and_ids_match_reference() {
        // Round-trip from the load flow: whatever loads, plans.
        let rt = tokio::runtime::Runtime::new().expect("rt");
        let layout = rt.block_on(async {
            let session = Session::spawn(Box::new(SimLink::new()))
                .await
                .expect("spawn");
            load_all(&session).await.expect("loads")
        });
        let plan = upload_plan(&layout);
        // Sim state: 6 buttons -> 2 chunks of 3; 2 3D records;
        // 5 turbo records -> 1 chunk; 2 slide records; 1 macro slot
        // with 2 points -> header + 1 point chunk.
        let buttons = plan
            .iter()
            .filter(|c| matches!(c, hl_protocol::command::ExtCommand::Bulk { cmd: 0x18, .. }))
            .count();
        assert_eq!(buttons, 2, "6 buttons = 2 chunks of 3");
        let geo = plan
            .iter()
            .filter(|c| matches!(c, hl_protocol::command::ExtCommand::Bulk { cmd: 0x1A, .. }))
            .count();
        assert_eq!(geo, 2, "one chunk per 3D record");
        let turbo = plan
            .iter()
            .filter(|c| matches!(c, hl_protocol::command::ExtCommand::Bulk { cmd: 0x25, .. }))
            .count();
        assert_eq!(turbo, 1, "5 turbo records = 1 chunk of 5");
        let slide = plan
            .iter()
            .filter(|c| matches!(c, hl_protocol::command::ExtCommand::Bulk { cmd: 0x26, .. }))
            .count();
        assert_eq!(slide, 2, "one chunk per slide record");
        let macro_chunks = plan
            .iter()
            .filter(|c| matches!(c, hl_protocol::command::ExtCommand::Bulk { cmd: 0x27, .. }))
            .count();
        assert_eq!(macro_chunks, 2, "header + one point chunk");
        // Button chunk ids are record offsets 0 and 3.
        for (i, c) in plan
            .iter()
            .filter(|c| matches!(c, hl_protocol::command::ExtCommand::Bulk { cmd: 0x18, .. }))
            .enumerate()
        {
            let expected_id = u8::try_from(i * 3).unwrap_or(0);
            assert!(
                matches!(c, hl_protocol::command::ExtCommand::Bulk { id, .. } if *id == expected_id),
                "chunk {i} id"
            );
        }
        // Every chunk is exactly the reference batch size (15 bytes).
        for c in &plan {
            if let hl_protocol::command::ExtCommand::Bulk { cmd, data, .. } = c
                && (*cmd == 0x18 || *cmd == 0x25)
            {
                assert_eq!(data.len(), 15, "full batch of records");
            }
        }
    }

    #[tokio::test]
    async fn upload_plan_chunks_all_ack_through_the_session() {
        // The sim acks extended commands: every planned chunk must
        // round-trip through the session without error.
        let session = Session::spawn(Box::new(SimLink::new()))
            .await
            .expect("spawn");
        let layout = load_all(&session).await.expect("loads");
        let plan = upload_plan(&layout);
        assert!(!plan.is_empty(), "plan has chunks");
        for chunk in &plan {
            let cmd = chunk_cmd(chunk);
            let ev = session
                .request_ext(chunk.clone())
                .await
                .expect("chunk acked");
            assert!(
                matches!(ev, SessionEvent::FrameExchange { replied: true, cmd: c, .. } if c == cmd),
                "chunk ack"
            );
        }
    }

    fn chunk_cmd(c: &hl_protocol::command::ExtCommand) -> u8 {
        match c {
            hl_protocol::command::ExtCommand::Bulk { cmd, .. } => *cmd,
            _ => 0,
        }
    }
}
