//! Command catalogue (Spec: PROTO-0004).
//!
//! Builders produce [`Frame`]s given a [`crate::SeqState`] and a nonce.
//! IDs and payload shapes are evidenced (EV-C-05); semantic names marked
//! `Unverified` in doc comments still need hardware confirmation
//! (docs/status/UNKNOWNS.md U-2).

use crate::frame::Frame;
use crate::seq::SeqState;

/// Command IDs (frame byte 0). Spec: PROTO-0004.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum CommandId {
    /// Device-info query (payload `03 DF A9 01` / `03 DF A9 02`).
    DeviceInfo = 0x16,
    /// Switch mode / storage slot (payload `02 04 s` or `03 04 s m`).
    ModeSwitch = 0x17,
    /// Read storage slot (payload `slot + 192`).
    ReadStorage = 0x18,
    /// Config-space command (0xDFAB/0xDFAC subcommands).
    Config = 0x1D,
    /// Cast-calibration block.
    CastCalibration = 0x29,
    /// Set 1-byte setting (page: general). Unverified page mapping.
    SetByteGeneral = 0x90,
    /// Handshake ping (empty payload).
    Ping = 0x91,
    /// Set 1-byte setting (page: motor). Unverified.
    SetByteMotor = 0x93,
    /// Send mode (发送模式) — storage switch with model negotiation.
    SendMode = 0x97,
    /// Set 1-byte setting. Unverified.
    SetBytePage98 = 0x98,
    /// Set 1-byte setting (page: trigger). Unverified.
    SetByteTrigger = 0x9A,
    /// Set 1-byte setting. Unverified.
    SetByteA4 = 0xA4,
    /// Set 1-byte setting. Unverified.
    SetByteA5 = 0xA5,
    /// Set 1-byte setting. Unverified.
    SetByteA6 = 0xA6,
    /// Set 1–2 byte settings (lighting/motors). Unverified.
    SetBytesLighting = 0xA7,
    /// Apply/commit (payload `01 01`).
    Apply = 0xA8,
    /// Settings write pair. Unverified.
    SetPairB0 = 0xB0,
    /// Set 1-byte setting. Unverified.
    SetByteB1 = 0xB1,
    /// Set 1-byte setting. Unverified.
    SetByteB2 = 0xB2,
    /// Set 1-byte setting. Unverified.
    SetByteB3 = 0xB3,
    /// Set 1-byte setting. Unverified.
    SetByteB4 = 0xB4,
    /// Settings write pair. Unverified.
    SetPairB5 = 0xB5,
    /// Set 1-byte setting. Unverified.
    SetByteB6 = 0xB6,
    /// Set 1-byte setting. Unverified.
    SetByteB7 = 0xB7,
    /// Response container (device→app, cmd 0x19).
    Response = 0x19,
    /// Button-state / layout data (device→app).
    ButtonData = 0x1F,
    /// Save/apply confirmation (device→app).
    SaveConfirm = 0x20,
    /// Readiness ack (device→app).
    Ready = 0x21,
    /// Readiness ack, new firmwares (device→app).
    ReadyNew = 0x23,
}

impl From<CommandId> for u8 {
    fn from(c: CommandId) -> u8 {
        c as u8
    }
}

/// A typed command with its builder inputs, ready to serialize.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Handshake ping (Spec: PROTO-0004, cmd 0x91).
    Ping,
    /// Device-info query, variant 1 or 2 (Spec: PROTO-0004, cmd 0x16).
    DeviceInfo {
        /// Variant byte (1 or 2).
        variant: u8,
    },
    /// Storage read (Spec: PROTO-0004, cmd 0x18): slot 0-based.
    ReadStorage {
        /// Storage slot (0..=3; the wire payload is `slot + 192`).
        slot: u8,
    },
    /// Config-space query (Spec: PROTO-0004 cmd 0x1D, `03 DF AB v`).
    ConfigQuery {
        /// Config selector byte.
        selector: u8,
    },
    /// Set current model/storage (cmd 0x1D; seq byte forced to 255).
    SetModel {
        /// Model id bits (packed per Spec: PROTO-0004).
        packed: u8,
    },
    /// Mode/storage switch (cmd 0x17/0x97; legacy `02 04 s` vs
    /// `03 04 s m` depending on device type).
    ModeSwitch {
        /// Storage slot.
        slot: u8,
        /// Negotiated model byte, if the device uses the 3-byte form.
        model: Option<u8>,
    },
    /// Generic 1-byte setting write (0x90 family).
    SetByte {
        /// Target command ID of the 0x90 family.
        id: KnownCommand,
        /// Setting value.
        value: u8,
    },
    /// Generic 2-byte setting write (0xA7/0xB0/0xB5 family).
    SetBytes {
        /// Target command ID.
        id: KnownCommand,
        /// First value.
        a: u8,
        /// Second value.
        b: u8,
    },
    /// Apply/commit (cmd 0xA8, payload `01 01`).
    Apply,
}

/// The subset of [`CommandId`] usable as a *builder target* for generic
/// setting writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnownCommand {
    /// cmd 0x90 family.
    General,
    /// cmd 0x93 family.
    Motor,
    /// cmd 0x98 family.
    Page98,
    /// cmd 0x9A family.
    Trigger,
    /// cmd 0xA4 family.
    A4,
    /// cmd 0xA5 family.
    A5,
    /// cmd 0xA6 family.
    A6,
    /// cmd 0xA7 family (1–2 bytes).
    Lighting,
    /// cmd 0xB0 family (pair).
    PairB0,
    /// cmd 0xB1 family.
    B1,
    /// cmd 0xB2 family.
    B2,
    /// cmd 0xB3 family.
    B3,
    /// cmd 0xB4 family.
    B4,
    /// cmd 0xB5 family (pair).
    PairB5,
    /// cmd 0xB6 family.
    B6,
    /// cmd 0xB7 family.
    B7,
}

impl KnownCommand {
    /// Wire command ID.
    #[must_use]
    pub fn id(self) -> u8 {
        match self {
            Self::General => 0x90,
            Self::Motor => 0x93,
            Self::Page98 => 0x98,
            Self::Trigger => 0x9A,
            Self::A4 => 0xA4,
            Self::A5 => 0xA5,
            Self::A6 => 0xA6,
            Self::Lighting => 0xA7,
            Self::PairB0 => 0xB0,
            Self::B1 => 0xB1,
            Self::B2 => 0xB2,
            Self::B3 => 0xB3,
            Self::B4 => 0xB4,
            Self::PairB5 => 0xB5,
            Self::B6 => 0xB6,
            Self::B7 => 0xB7,
        }
    }
}

impl Command {
    /// Serialize to a plain [`Frame`], consuming a sequence number and a
    /// nonce.
    ///
    /// # Panics
    /// Never: payload lengths are protocol-bounded and validated by
    /// construction.
    #[must_use]
    pub fn build(&self, seq: &mut SeqState, nonce: u8) -> Frame {
        match self {
            Self::Ping => Frame::new(0x91, seq.next_seq(), nonce, &[]),
            Self::DeviceInfo { variant } => {
                let v = u8::from(*variant >= 2);
                Frame::new(0x16, seq.next_seq(), nonce, &[0x03, 0xDF, 0xA9, v + 1])
            }
            Self::ReadStorage { slot } => {
                Frame::new(0x18, seq.next_seq(), nonce, &[slot.wrapping_add(192)])
            }
            Self::ConfigQuery { selector } => {
                Frame::new(0x1D, seq.next_seq(), nonce, &[0x03, 0xDF, 0xAB, *selector])
            }
            Self::SetModel { packed } => {
                // The reference forces seq 255 for model-set frames
                // (EV-C-05); the SeqState still advances for parity.
                let _ignored = seq.next_seq();
                Frame::new(0x1D, 255, nonce, &[0x03, 0xDF, 0xAB, *packed])
            }
            Self::ModeSwitch { slot, model } => {
                let payload = match model {
                    Some(m) => vec![0x03, 0x04, *slot, *m],
                    None => vec![0x02, 0x04, *slot],
                };
                Frame::new(0x97, seq.next_seq(), nonce, &payload)
            }
            Self::SetByte { id, value } => Frame::new(id.id(), seq.next_seq(), nonce, &[*value]),
            Self::SetBytes { id, a, b } => Frame::new(id.id(), seq.next_seq(), nonce, &[*a, *b]),
            Self::Apply => Frame::new(0xA8, seq.next_seq(), nonce, &[0x01, 0x01]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_is_five_bytes() {
        let mut seq = SeqState::new();
        let f = Command::Ping.build(&mut seq, 0x37);
        assert_eq!(f.cmd, 0x91);
        assert_eq!(f.payload.len(), 0);
        assert_eq!(f.wire_len(), 5);
    }

    #[test]
    fn device_info_variants() {
        let mut seq = SeqState::new();
        let f = Command::DeviceInfo { variant: 1 }.build(&mut seq, 1);
        assert_eq!(f.payload, vec![0x03, 0xDF, 0xA9, 0x01]);
        let f2 = Command::DeviceInfo { variant: 2 }.build(&mut seq, 1);
        assert_eq!(f2.payload, vec![0x03, 0xDF, 0xA9, 0x02]);
    }

    #[test]
    fn read_storage_offsets_by_192() {
        let mut seq = SeqState::new();
        let f = Command::ReadStorage { slot: 0 }.build(&mut seq, 0);
        assert_eq!(f.payload, vec![192]);
        let f = Command::ReadStorage { slot: 3 }.build(&mut seq, 0);
        assert_eq!(f.payload, vec![195]);
    }

    #[test]
    fn model_set_forces_seq_255() {
        let mut seq = SeqState::new();
        let f = Command::SetModel { packed: 0x2A }.build(&mut seq, 9);
        assert_eq!(f.seq, 255);
        assert_eq!(f.payload, vec![0x03, 0xDF, 0xAB, 0x2A]);
    }

    #[test]
    fn mode_switch_legacy_and_new_forms() {
        let mut seq = SeqState::new();
        let legacy = Command::ModeSwitch {
            slot: 2,
            model: None,
        }
        .build(&mut seq, 0);
        assert_eq!(legacy.payload, vec![0x02, 0x04, 0x02]);
        let new = Command::ModeSwitch {
            slot: 2,
            model: Some(0x15),
        }
        .build(&mut seq, 0);
        assert_eq!(new.payload, vec![0x03, 0x04, 0x02, 0x15]);
    }

    #[test]
    fn apply_payload() {
        let mut seq = SeqState::new();
        let f = Command::Apply.build(&mut seq, 0);
        assert_eq!(f.cmd, 0xA8);
        assert_eq!(f.payload, vec![0x01, 0x01]);
    }
}
