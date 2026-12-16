//! Deterministic `KeyLinker` device simulator.
//!
//! Speaks the real codec: wire-decodes incoming frames, verifies the
//! checksum, answers with wire-encoded response frames. Used by tests and
//! by the desktop app's demo mode — never against real hardware claims.
//!
//! Spec: PROTO-0002, PROTO-0003, PROTO-0004, PROTO-0005.

use std::collections::HashMap;

use hl_mapping::ck_layout::{
    Button3DRecord, ButtonRecord, MacroPoint, SlideScreenRecord, TurboRecord,
};
use hl_protocol::command::CommandId;
use hl_protocol::frame::Frame;
use hl_protocol::wire::{decode_wire, encode_wire};

/// The phase-trigger parameter (matches the editor flow; `0xC0`).
const PHASE_TRIGGER: u8 = 192;

/// What the simulator did with one incoming wire frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimAction {
    /// Replied with these wire frames (one or more — data-bearing
    /// commands may legitimately answer in multiple frames).
    Replied(Vec<Vec<u8>>),
    /// Frame was valid but no reply is generated (device stays silent).
    Silent,
    /// Frame was dropped (checksum/length/wire error — mirrors reference
    /// behaviour of silent drops, EV-C-02).
    Dropped,
}

/// Simulated device configuration state (what queries report and op
/// writes mutate).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceState {
    /// Storage model byte from the device-info response.
    pub storage_model: u8,
    /// Negotiated model id.
    pub model: u8,
    /// Device type (8 = legacy shape, 9 = extended).
    pub device_type: u8,
    /// Device name reported by the `0x90` query.
    pub name: String,
    /// Button-map record count (`0x98` count form).
    pub button_map_records: u8,
    /// Layout count (`0x9A` count form).
    pub layout_count: u8,
    /// Turbo record count (`0xA5` count form).
    pub turbo_records: u8,
    /// Slide-screen record count (`0xA6` count form).
    pub slide_records: u8,
    /// Op writes (`0xB0`) recorded as address → value.
    pub settings: HashMap<u8, u8>,
    /// Handshake identity (`0x91` reply, reference `b1.S0`): the demo
    /// profile identifies as the catalogued JSMG pair `1001`/`1001` on
    /// firmware `1.00` with class 2 / sensor 1 / model 7 — the profile
    /// whose OTA catalogue entry (v1.02) is live and downloadable.
    pub profile: [u8; 7],
}

impl Default for DeviceState {
    fn default() -> Self {
        Self {
            storage_model: 0,
            model: 1,
            device_type: 9,
            name: "Hyperlink Sim".to_owned(),
            button_map_records: 6,
            layout_count: 2,
            turbo_records: 5,
            slide_records: 2,
            settings: HashMap::new(),
            profile: [0x10, 0x01, 0x10, 0x01, 0x01, 0x00, 0x57],
        }
    }
}

/// The simulator.
///
/// Deterministic: the reply nonce is derived from the request, and no
/// clocks or randomness are consulted. Sequence bytes follow the same
/// alternating-bit rule as the app side. Reply payload forms follow the
/// reference's `b1.j` rules: normal form (size byte + data) for acks
/// and short payloads, stream form (whole payload as data) for the
/// always-stream codes (`0xB0`, `0xA8`, `0xB6`).
pub struct DeviceSim {
    state: DeviceState,
}

impl DeviceSim {
    /// New simulator with default device state.
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: DeviceState::default(),
        }
    }

    /// Current device state (for assertions).
    #[must_use]
    pub fn state(&self) -> &DeviceState {
        &self.state
    }

    /// Feed one wire frame in; get the device's action back.
    pub fn feed_wire(&mut self, wire: &[u8]) -> SimAction {
        let Ok(plain) = decode_wire(wire) else {
            return SimAction::Dropped;
        };
        let Ok(frame) = Frame::parse(&plain) else {
            // Extended-header chunk (byte 1 is the packed length/id,
            // not the total length): ack by echoing byte 2 (the packed
            // seq) if the chunk family is ack-able.
            if let [cmd, packed_len, seq, nonce, ..] = plain.as_slice()
                && packed_len & 0x80 != 0
                && matches!(cmd, 0x16 | 0x17 | 0x18 | 0x1A | 0x1B | 0x24..=0x27 | 0x31..=0x37)
            {
                let reply = Frame::new(
                    u8::from(CommandId::Response),
                    *seq,
                    nonce.wrapping_add(1),
                    &[],
                );
                return Self::encode(&[reply]);
            }
            return SimAction::Dropped;
        };
        match frame.cmd {
            c if c == u8::from(CommandId::Ping) => {
                // Handshake reply: the device-profile block (reference
                // `b1.S0`), not a bare ack — the profile bytes ARE the
                // reply payload.
                let reply = Frame::new(
                    u8::from(CommandId::Response),
                    frame.seq,
                    frame.rand.wrapping_add(1),
                    &self.state.profile,
                );
                Self::encode(&[reply])
            }
            c if c == u8::from(CommandId::DeviceInfo) => {
                // Extended model report: payload echoes request then the
                // model byte (Spec: PROTO-0004 response forms).
                let mut payload = frame.payload.clone();
                payload.push(self.state.model);
                let reply = Frame::new(
                    u8::from(CommandId::Response),
                    frame.seq,
                    frame.rand.wrapping_add(1),
                    &payload,
                );
                Self::encode(&[reply])
            }
            c if c == u8::from(CommandId::Ready) || c == u8::from(CommandId::ReadyNew) => {
                SimAction::Silent
            }
            c if c == u8::from(CommandId::NameQuery) => self.name_reply(&frame),
            c if c == u8::from(CommandId::SettingQuery) => self.setting_reply(&frame),
            c if c == u8::from(CommandId::ButtonMapQuery) => self.button_map_reply(&frame),
            c if c == u8::from(CommandId::LayoutQuery) => self.layout_reply(&frame),
            c if c == u8::from(CommandId::TurboQuery) => self.turbo_reply(&frame),
            c if c == u8::from(CommandId::SlideScreenQuery) => self.slide_screen_reply(&frame),
            c if c == u8::from(CommandId::MacroQuery) => Self::macro_reply(&frame),
            // Editor op (0xB0): record the pair as a setting write and
            // echo it back (always-stream form).
            c if c == u8::from(CommandId::EditorOp) => {
                if let (Some(&param), Some(&mode)) = (frame.payload.first(), frame.payload.get(1)) {
                    self.state.settings.insert(param, mode);
                }
                let echo = frame.payload.clone();
                Self::reply_with(&frame, &echo)
            }
            // Single/dual-param ops: echo the params.
            c if is_op_code(c) => {
                let echo = frame.payload.clone();
                Self::reply_with(&frame, &echo)
            }
            // Extended-header chunk uploads (0x18/0x1A/0x24-0x27 in
            // extended form): ack with an empty reply (reference
            // per-frame ack family, e1 cases 22-24/36-39).
            // 0x1E (apply/Leave, builder N) acks with the fixed
            // reply form: payload 02 DF AB (evidence the e1 dispatch
            // answers the apply with the confirm bytes).
            0x1E => {
                let reply = Frame::new(
                    u8::from(CommandId::Response),
                    frame.seq,
                    frame.rand.wrapping_add(1),
                    &[0x02, 0xDF, 0xAB],
                );
                Self::encode(&[reply])
            }
            0x16 | 0x17 | 0x18 | 0x1A | 0x1B | 0x24..=0x27 => {
                let reply = Frame::new(
                    u8::from(CommandId::Response),
                    frame.seq,
                    frame.rand.wrapping_add(1),
                    &[],
                );
                Self::encode(&[reply])
            }
            _ => SimAction::Silent,
        }
    }

    /// Device-name query: normal form `[size, name…]`.
    fn name_reply(&self, request: &Frame) -> SimAction {
        let name = self.state.name.as_bytes();
        let mut payload = Vec::with_capacity(name.len() + 1);
        payload.push(u8::try_from(name.len()).unwrap_or(u8::MAX));
        payload.extend_from_slice(name);
        Self::reply_with(request, &payload)
    }

    /// Setting query by address: normal form `[1, value]`.
    fn setting_reply(&self, request: &Frame) -> SimAction {
        let addr = request.payload.first().copied().unwrap_or(0);
        let value = self.state.settings.get(&addr).copied().unwrap_or(0);
        Self::reply_with(request, &[1, value])
    }

    /// Button-map query: the phase trigger (192) answers with the
    /// count form `[1, count]`; record offsets carry three 5-byte
    /// records per request (evidence `V(192)` + `H0`).
    fn button_map_reply(&self, request: &Frame) -> SimAction {
        let offset = request.payload.first().copied().unwrap_or(0);
        let payload = if offset == PHASE_TRIGGER {
            vec![1, self.state.button_map_records]
        } else {
            let mut out = Vec::new();
            for i in 0..3u8 {
                let r = ButtonRecord {
                    button_one: offset.wrapping_mul(3).wrapping_add(i),
                    button_two: 0,
                    x: 100 * u16::from(i + 1),
                    y: 200 * u16::from(i + 1),
                };
                out.extend_from_slice(&r.encode());
            }
            out
        };
        Self::reply_with(request, &payload)
    }

    /// Layout query: the phase trigger answers with the count form;
    /// layout indices answer with a full 8-byte 3D record (first byte
    /// = `index | 128`, per reference `C0`).
    fn layout_reply(&self, request: &Frame) -> SimAction {
        let index = request.payload.first().copied().unwrap_or(0);
        let payload = if index == PHASE_TRIGGER {
            vec![1, self.state.layout_count]
        } else {
            let rec = Button3DRecord {
                index,
                sensitivity: 32,
                x: 600,
                y: 1100,
                radius: 250,
            };
            rec.encode(false).to_vec()
        };
        Self::reply_with(request, &payload)
    }

    /// Turbo query: the phase trigger answers with the count; record
    /// offsets carry five 3-byte turbo records per request (evidence
    /// `a0(i)` stride 5 + `y0`/`R0`).
    fn turbo_reply(&self, request: &Frame) -> SimAction {
        let index = request.payload.first().copied().unwrap_or(0);
        let payload = if index == PHASE_TRIGGER {
            vec![1, self.state.turbo_records]
        } else {
            let mut out = Vec::new();
            for i in 0..5u8 {
                let rec = TurboRecord {
                    index: index.wrapping_add(i),
                    enabled: true,
                    keep_time: 40,
                    interval_time: 10,
                };
                out.extend_from_slice(&rec.encode());
            }
            out
        };
        Self::reply_with(request, &payload)
    }

    /// Slide-screen query: the phase trigger answers with the count;
    /// indices answer with a full 8-byte slide record (evidence
    /// `Z(i)`/`Q0`).
    fn slide_screen_reply(&self, request: &Frame) -> SimAction {
        let index = request.payload.first().copied().unwrap_or(0);
        let payload = if index == PHASE_TRIGGER {
            vec![1, self.state.slide_records]
        } else {
            let rec = SlideScreenRecord {
                index,
                enabled: true,
                repeat: false,
                synchronization: false,
                wait_time1: 10,
                duration_time1: 20,
                wait_time2: 30,
                duration_time2: 40,
                x2: 1000,
                y2: 2000,
            };
            rec.encode().to_vec()
        };
        Self::reply_with(request, &payload)
    }

    /// Macro query: the phase trigger answers with a 9-byte
    /// enumeration header (slot 1 flagged, slot 2 plain, terminator);
    /// slots answer with two 5-byte macro-point records (evidence
    /// `I0`/`K0`).
    fn macro_reply(request: &Frame) -> SimAction {
        let slot = request.payload.first().copied().unwrap_or(0);
        let payload = if slot == PHASE_TRIGGER {
            vec![0, 0x81, 0x02, 0, 0, 0, 0, 0, 0]
        } else {
            let mut out = Vec::new();
            for i in 0..2u16 {
                let p = MacroPoint {
                    wait_time: 10,
                    duration_time: 20,
                    x: 300 + i * 100,
                    y: 600 + i * 100,
                };
                out.extend_from_slice(&p.encode());
            }
            out
        };
        Self::reply_with(request, &payload)
    }

    fn reply_with(request: &Frame, payload: &[u8]) -> SimAction {
        let reply = Frame::new(
            u8::from(CommandId::Response),
            request.seq,
            request.rand.wrapping_add(1),
            payload,
        );
        Self::encode(&[reply])
    }

    fn encode(frames: &[Frame]) -> SimAction {
        // Responses echo the request's seq byte (Spec: PROTO-0004,
        // evidence EV-C-02: the app correlates replies by the echoed
        // seq); no device-side renumbering.
        let mut wires = Vec::with_capacity(frames.len());
        for f in frames {
            match encode_wire(&f.to_bytes()) {
                Ok(w) => wires.push(w),
                Err(_) => return SimAction::Dropped,
            }
        }
        SimAction::Replied(wires)
    }
}

impl Default for DeviceSim {
    fn default() -> Self {
        Self::new()
    }
}

/// Op codes `0xB1`–`0xB7` (single/two-param editor ops).
const fn is_op_code(cmd: u8) -> bool {
    matches!(cmd, 0xB1..=0xB7)
}

#[cfg(test)]
#[allow(clippy::panic, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use hl_protocol::command::Command;
    use hl_protocol::seq::SeqState;
    use hl_protocol::wire::encode_wire;

    fn talk(sim: &mut DeviceSim, cmd: &Command) -> Vec<Vec<u8>> {
        let mut seq = SeqState::new();
        let frame = cmd.build(&mut seq, 0x42);
        let wire = encode_wire(&frame.to_bytes()).expect("encodable");
        match sim.feed_wire(&wire) {
            SimAction::Replied(w) => w,
            other => panic!("expected reply, got {other:?}"),
        }
    }

    fn first_frame(wires: &[Vec<u8>]) -> Frame {
        assert!(!wires.is_empty(), "at least one reply");
        let plain = hl_protocol::wire::decode_wire(&wires[0]).expect("decodes");
        Frame::parse(&plain).expect("valid frame")
    }

    #[test]
    fn ping_gets_acked_with_matching_seq() {
        let mut sim = DeviceSim::new();
        let wires = talk(&mut sim, &Command::Ping);
        let frame = first_frame(&wires);
        assert_eq!(frame.cmd, u8::from(CommandId::Response));
        assert_eq!(frame.seq, 1); // the seq the app used
    }

    #[allow(clippy::indexing_slicing)]
    #[test]
    fn corrupt_frames_are_dropped() {
        let mut sim = DeviceSim::new();
        let mut seq = SeqState::new();
        let frame = Command::Ping.build(&mut seq, 0x42);
        let mut wire = encode_wire(&frame.to_bytes()).expect("encodable");
        // Corrupt the checksum byte: the device must drop the frame.
        let last = wire.len() - 1;
        wire[last] ^= 0xFF;
        assert_eq!(sim.feed_wire(&wire), SimAction::Dropped);
    }

    #[test]
    fn editor_op_records_the_setting_pair() {
        let mut sim = DeviceSim::new();
        let wires = talk(&mut sim, &Command::EditorOp { param: 3, mode: 4 });
        assert_eq!(wires.len(), 1);
        assert_eq!(sim.state().settings.get(&3), Some(&4));
        let frame = first_frame(&wires);
        assert_eq!(frame.payload, vec![3, 4]);
    }

    #[test]
    fn name_query_answers_normal_form() {
        let mut sim = DeviceSim::new();
        let wires = talk(&mut sim, &Command::ReadName { expect_len: 13 });
        let frame = first_frame(&wires);
        // Normal form: size byte then the name bytes.
        let name = sim.state().name.clone();
        let mut expected = vec![u8::try_from(name.len()).unwrap()];
        expected.extend_from_slice(name.as_bytes());
        assert_eq!(frame.payload, expected);
    }

    #[test]
    fn setting_query_reports_stored_value() {
        let mut sim = DeviceSim::new();
        sim.state.settings.insert(7, 0x2A);
        let wires = talk(&mut sim, &Command::ReadSetting { address: 7 });
        let frame = first_frame(&wires);
        assert_eq!(frame.payload, vec![1, 0x2A]);
    }

    #[test]
    fn button_map_trigger_then_records() {
        let mut sim = DeviceSim::new();
        let n = sim.state().button_map_records;
        // The phase trigger answers with the count form.
        let frame = first_frame(&talk(&mut sim, &Command::ReadButtonMap { offset: 192 }));
        assert_eq!(frame.payload, vec![1, n]);
        // Record offsets answer with three 5-byte records (stream
        // form — 15 data bytes).
        let frame = first_frame(&talk(&mut sim, &Command::ReadButtonMap { offset: 0 }));
        assert_eq!(frame.payload.len(), 15);
        let rec = ButtonRecord::decode(&frame.payload[0..5]).expect("record decodes");
        assert_eq!(rec.button_one, 0); // first record of batch 0
    }

    #[test]
    fn layout_phase_trigger_answers_count() {
        let mut sim = DeviceSim::new();
        let s = sim.state().layout_count;
        let frame = first_frame(&talk(&mut sim, &Command::ReadLayout { index: 192 }));
        assert_eq!(frame.payload, vec![1, s]);
        // Per-index query: a full 8-byte 3D record, first byte
        // 128 + index.
        let frame = first_frame(&talk(&mut sim, &Command::ReadLayout { index: 2 }));
        assert_eq!(frame.payload.len(), 8);
        assert_eq!(frame.payload[0], 130);
        let rec = Button3DRecord::decode(&frame.payload).expect("decodes");
        assert_eq!(rec.index, 2);
        assert_eq!(rec.sensitivity, 32);
    }

    #[test]
    fn macro_header_and_slot_data() {
        let mut sim = DeviceSim::new();
        let frame = first_frame(&talk(
            &mut sim,
            &Command::ReadMacro {
                slot: 192,
                second: None,
            },
        ));
        assert_eq!(frame.payload.len(), 9);
        assert_eq!(frame.payload[1], 0x81); // slot 1, flagged
        let frame = first_frame(&talk(
            &mut sim,
            &Command::ReadMacro {
                slot: 1,
                second: None,
            },
        ));
        // Two 5-byte macro-point records.
        assert_eq!(frame.payload.len(), 10);
        let p = MacroPoint::decode(&frame.payload[0..5]).expect("point decodes");
        assert_eq!(p.wait_time, 10);
        assert_eq!(p.x, 300);
    }

    #[test]
    fn op_codes_echo_params() {
        let mut sim = DeviceSim::new();
        let wires = talk(
            &mut sim,
            &Command::OpByte {
                cmd: hl_protocol::command::OpCommand::B7,
                param: 9,
            },
        );
        let frame = first_frame(&wires);
        assert_eq!(frame.payload, vec![9]);
    }

    #[test]
    fn device_info_reports_model() {
        let mut sim = DeviceSim::new();
        let wires = talk(&mut sim, &Command::DeviceInfo { variant: 1 });
        let frame = first_frame(&wires);
        assert_eq!(frame.payload.last(), Some(&sim.state().model));
    }
}
