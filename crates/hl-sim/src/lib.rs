//! Deterministic `KeyLinker` device simulator.
//!
//! Speaks the real codec: wire-decodes incoming frames, verifies the
//! checksum, answers with wire-encoded response frames. Used by tests and
//! by the desktop app's demo mode — never against real hardware claims.
//!
//! Spec: PROTO-0002, PROTO-0003, PROTO-0004, PROTO-0005.

use std::collections::HashMap;

use hl_protocol::command::CommandId;
use hl_protocol::frame::Frame;
use hl_protocol::wire::{decode_wire, encode_wire};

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
    /// Op writes (`0xB0`) recorded as address → value.
    pub settings: HashMap<u8, u8>,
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
            settings: HashMap::new(),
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
            return SimAction::Dropped;
        };
        match frame.cmd {
            c if c == u8::from(CommandId::Ping) => {
                // Bare ack: cmd 0x19, echo seq, empty payload.
                let reply = Frame::new(
                    u8::from(CommandId::Response),
                    frame.seq,
                    frame.rand.wrapping_add(1),
                    &[],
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

    /// Button-map query: offset 0 reports the record count (normal
    /// form `[1, count]`); other offsets carry three 5-byte records
    /// (stream form — 15 data bytes).
    fn button_map_reply(&self, request: &Frame) -> SimAction {
        let offset = request.payload.first().copied().unwrap_or(0);
        let payload = if offset == 0 {
            vec![1, self.state.button_map_records]
        } else {
            let base = offset.wrapping_mul(5);
            (0..15u8).map(|i| base.wrapping_add(i)).collect()
        };
        Self::reply_with(request, &payload)
    }

    /// Layout query: index 192 is the phase trigger and answers with
    /// the count form; layout indices answer with 3D data (first byte
    /// = 128 + index, per reference `C0`).
    fn layout_reply(&self, request: &Frame) -> SimAction {
        let index = request.payload.first().copied().unwrap_or(0);
        let payload = if index == 192 {
            vec![1, self.state.layout_count]
        } else {
            vec![index.wrapping_add(128), 0x11, 0x22, 0x33]
        };
        Self::reply_with(request, &payload)
    }

    /// Turbo query: phase trigger vs per-button turbo data.
    fn turbo_reply(&self, request: &Frame) -> SimAction {
        let index = request.payload.first().copied().unwrap_or(0);
        let payload = if index == 192 {
            vec![1, self.state.layout_count]
        } else {
            vec![index.wrapping_add(128), 0x0A]
        };
        Self::reply_with(request, &payload)
    }

    /// Slide-screen query: phase trigger vs per-button data
    /// (index = low 5 bits of the first byte).
    fn slide_screen_reply(&self, request: &Frame) -> SimAction {
        let index = request.payload.first().copied().unwrap_or(0);
        let payload = if index == 192 {
            vec![1, self.state.button_map_records]
        } else {
            vec![index & 0x1F, 0x55, 0x66]
        };
        Self::reply_with(request, &payload)
    }

    /// Macro query: slot 192 answers with a 9-byte enumeration header;
    /// slots answer with (slot, 5-byte record) data.
    fn macro_reply(request: &Frame) -> SimAction {
        let slot = request.payload.first().copied().unwrap_or(0);
        let payload = if slot == 192 {
            // Header: byte 1 = first entry (slot 1, flagged), byte 2 =
            // slot 2, byte 3 = terminator.
            vec![0, 0x81, 0x02, 0, 0, 0, 0, 0, 0]
        } else {
            let mut p = vec![slot & 0x1F];
            p.extend_from_slice(&[1, 2, 3, 4, 5]);
            p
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
    fn button_map_count_then_records() {
        let mut sim = DeviceSim::new();
        let n = sim.state().button_map_records;
        // Offset 0: count form.
        let frame = first_frame(&talk(&mut sim, &Command::ReadButtonMap { offset: 0 }));
        assert_eq!(frame.payload, vec![1, n]);
        // Offset 1: three 5-byte records, stream form.
        let frame = first_frame(&talk(&mut sim, &Command::ReadButtonMap { offset: 1 }));
        assert_eq!(frame.payload.len(), 15);
        assert_eq!(frame.payload[0], 5); // base = offset * 5
    }

    #[test]
    fn layout_phase_trigger_answers_count() {
        let mut sim = DeviceSim::new();
        let s = sim.state().layout_count;
        let frame = first_frame(&talk(&mut sim, &Command::ReadLayout { index: 192 }));
        assert_eq!(frame.payload, vec![1, s]);
        // Per-index query: 3D data with the button byte at 128 + index.
        let frame = first_frame(&talk(&mut sim, &Command::ReadLayout { index: 2 }));
        assert_eq!(frame.payload, vec![130, 0x11, 0x22, 0x33]);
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
        let frame = first_frame(&talk(
            &mut sim,
            &Command::ReadMacro {
                slot: 1,
                second: None,
            },
        ));
        assert_eq!(frame.payload, vec![1, 1, 2, 3, 4, 5]);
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
