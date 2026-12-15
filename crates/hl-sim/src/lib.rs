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
use hl_protocol::seq::SeqState;
use hl_protocol::wire::{decode_wire, encode_wire};

/// What the simulator did with one incoming wire frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimAction {
    /// Replied with this wire frame.
    Replied(Vec<u8>),
    /// Frame was valid but no reply is generated (device stays silent).
    Silent,
    /// Frame was dropped (checksum/length/wire error — mirrors reference
    /// behaviour of silent drops, EV-C-02).
    Dropped,
}

/// Simulated device configuration state (what settings commands mutate).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceState {
    /// Storage model byte from the device-info response.
    pub storage_model: u8,
    /// Negotiated model id.
    pub model: u8,
    /// Device type (8 = legacy shape, 9 = extended).
    pub device_type: u8,
    /// Last applied 1-byte settings per command id.
    pub settings: HashMap<u8, u8>,
}

impl Default for DeviceState {
    fn default() -> Self {
        Self {
            storage_model: 0,
            model: 1,
            device_type: 9,
            settings: HashMap::new(),
        }
    }
}

/// The simulator.
///
/// Deterministic: the reply nonce is derived from the request, and no
/// clocks or randomness are consulted. Sequence bytes follow the same
/// alternating-bit rule as the app side.
pub struct DeviceSim {
    state: DeviceState,
    seq: SeqState,
}

impl DeviceSim {
    /// New simulator with default device state.
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: DeviceState::default(),
            seq: SeqState::new(),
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
                // Bare ack: cmd 0x19, echo seq, empty payload → len 8.
                let reply = Frame::new(
                    u8::from(CommandId::Response),
                    frame.seq,
                    frame.rand.wrapping_add(1),
                    &[],
                );
                self.encode(&reply)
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
                self.encode(&reply)
            }
            c if c == u8::from(CommandId::Ready) || c == u8::from(CommandId::ReadyNew) => {
                SimAction::Silent
            }
            c if is_setting_write(c) => {
                if let Some(&v) = frame.payload.first() {
                    self.state.settings.insert(c, v);
                }
                if let Some(&v) = frame.payload.get(1) {
                    self.state.settings.insert(c, v);
                }
                let reply = Frame::new(
                    u8::from(CommandId::Response),
                    frame.seq,
                    frame.rand.wrapping_add(1),
                    &[],
                );
                self.encode(&reply)
            }
            _ => SimAction::Silent,
        }
    }

    fn encode(&mut self, frame: &Frame) -> SimAction {
        let seq = self.seq.next_seq();
        let mut bytes = frame.to_bytes();
        if Frame::reseq(&mut bytes, seq).is_none() {
            return SimAction::Dropped;
        }
        match encode_wire(&bytes) {
            Ok(w) => SimAction::Replied(w),
            Err(_) => SimAction::Dropped,
        }
    }
}

impl Default for DeviceSim {
    fn default() -> Self {
        Self::new()
    }
}

fn is_setting_write(cmd: u8) -> bool {
    matches!(
        cmd,
        0x90 | 0x93 | 0x98 | 0x9A | 0xA4..=0xA7 | 0xB0..=0xB7
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use hl_protocol::command::Command;
    use hl_protocol::wire::encode_wire;

    fn talk(sim: &mut DeviceSim, cmd: &Command) -> SimAction {
        let mut seq = SeqState::new();
        let frame = cmd.build(&mut seq, 0x42);
        let wire = encode_wire(&frame.to_bytes()).expect("encodable");
        sim.feed_wire(&wire)
    }

    #[test]
    fn ping_gets_acked_with_matching_seq() {
        let mut sim = DeviceSim::new();
        let action = talk(&mut sim, &Command::Ping);
        let Some(SimAction::Replied(wire)) = Some(action) else {
            unreachable!("expected reply");
        };
        let plain = hl_protocol::wire::decode_wire(&wire).expect("decodes");
        let frame = Frame::parse(&plain).expect("valid frame");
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
    fn setting_write_updates_state() {
        let mut sim = DeviceSim::new();
        let action = talk(
            &mut sim,
            &Command::SetByte {
                id: hl_protocol::command::KnownCommand::Motor,
                value: 3,
            },
        );
        assert!(matches!(action, SimAction::Replied(_)));
        assert_eq!(sim.state().settings.get(&0x93), Some(&3));
    }

    #[test]
    fn device_info_reports_model() {
        let mut sim = DeviceSim::new();
        let SimAction::Replied(wire) = talk(&mut sim, &Command::DeviceInfo { variant: 1 }) else {
            unreachable!("expected reply");
        };
        let frame = Frame::parse(&hl_protocol::wire::decode_wire(&wire).expect("d")).expect("f");
        assert_eq!(frame.payload.last(), Some(&sim.state().model));
    }
}
