//! `KeyLinker` protocol codecs.
//!
//! Pure, I/O-free implementation of the wire protocol spoken by `KeyLinker`
//! devices: frame encoding (`frame`), the table-driven checksum
//! (`checksum`), the wire obfuscation codec (`wire`), sequence-byte logic
//! (`seq`) and the command catalogue (`command`).
//!
//! Layering: nothing in this crate performs I/O, owns global state, or
//! depends on an async runtime. Everything is fuzz- and property-tested
//! against the vectors in `tests/vectors/`.
//!
//! Specs: `spec/PROTO-0002-framing.md`, `spec/PROTO-0003-wire-codec.md`,
//! `spec/PROTO-0004-commands.md` (repo root).

pub mod checksum;
pub mod command;
pub mod device;
pub mod ext_header;
pub mod frame;
pub mod reassemble;
pub mod response;
pub mod seq;
/// Ground-truth constant tables (Spec: PROTO-0002/0003; EV-D-01).
pub mod tables;
pub mod wire;

pub use checksum::{frame_checksum, verify_frame_checksum};
pub use command::{Command, CommandId, OpCommand};
pub use device::DeviceProfile;
pub use frame::{Frame, FrameError, MAX_FRAME_LEN};
pub use seq::{ExtendedHeader, SeqState};
pub use wire::{MAX_PLAIN_FRAME_LEN, WireDecodeError, decode_wire, encode_wire};

use uuid::Uuid;

/// GATT service used for all normal device traffic.
///
/// Spec: PROTO-0001. Evidence: EV-B-02.
pub const COMMAND_SERVICE: Uuid = Uuid::from_bytes([
    0xd7, 0xf0, 0x10, 0xe0, 0x66, 0x0d, 0x46, 0xe9, 0x96, 0xc3, 0x19, 0xc4, 0x14, 0x8b, 0xda, 0xb5,
]);

/// GATT characteristic for app→device writes on [`COMMAND_SERVICE`].
///
/// Spec: PROTO-0001. Evidence: EV-B-02.
pub const COMMAND_WRITE_CHAR: Uuid = Uuid::from_bytes([
    0xd7, 0xf0, 0x10, 0xe1, 0x66, 0x0d, 0x46, 0xe9, 0x96, 0xc3, 0x19, 0xc4, 0x14, 0x8b, 0xda, 0xb5,
]);

/// GATT characteristic for device→app notifications on [`COMMAND_SERVICE`].
///
/// Spec: PROTO-0001. Evidence: EV-B-02.
pub const COMMAND_NOTIFY_CHAR: Uuid = Uuid::from_bytes([
    0xd7, 0xf0, 0x10, 0xe2, 0x66, 0x0d, 0x46, 0xe9, 0x96, 0xc3, 0x19, 0xc4, 0x14, 0x8b, 0xda, 0xb5,
]);

/// GATT service used exclusively during firmware update.
///
/// Spec: PROTO-0006. Evidence: EV-B-03.
pub const OTA_SERVICE: Uuid = Uuid::from_bytes([
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x19, 0x12,
]);

/// GATT characteristic for OTA data (write-no-response + read-back).
///
/// Spec: PROTO-0006. Evidence: EV-B-03.
pub const OTA_CHAR: Uuid = Uuid::from_bytes([
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x2b, 0x12,
]);
