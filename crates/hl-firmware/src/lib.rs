//! Firmware update engine — the `s1` DFU protocol port (evidence
//! `s1/u.java`, `s1/b.java`, `s1/c.java`, `s1/d.java` from the
//! reference APK; verified against the live OTA service's JSMG
//! firmware download).
//!
//! Two layers:
//! - [`packet`]: the wire commands (bootloader magic, start, init,
//!   data, positioned data, offset probe) with the `ff12` service
//!   UUIDs and the MTU-517 chunk math.
//! - [`engine`]: the transfer driver (position, chunk size, command
//!   sequence, resume). The link I/O is deliberately left to the
//!   caller — per project safety rules, flashing a real device
//!   needs the verification rig first.
//!
//! The image itself is opaque: the app streams the downloaded file
//! as-is in chunks and the device bootloader decrypts it. Integrity
//! is the OTA metadata's `mdf` field = the file's MD5.

pub mod engine;
pub mod packet;

pub use engine::{FailureKind, UpdateEngine};
pub use packet::{
    DEFAULT_MTU, MAX_CHUNK, OTA_MAGIC, OTA_RX_UUID, OTA_SERVICE_UUID, OTA_TX_UUID, OtaPacketError,
    data_frame, init_frame, next_seq, offset_frame, positioned_frame, start_frame,
};
