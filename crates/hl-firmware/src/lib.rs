//! Firmware update engine (Spec: PROTO-0006).
//!
//! Two layers:
//! - [`packet`]: pure OTA packet construction (16-byte chunks, CRC-16,
//!   control frames) — fully implemented and vector-tested.
//! - [`engine`]: the typed transfer state machine (client side). The
//!   link-driving part is deliberately **not** wired to a transport yet:
//!   per project safety rules, firmware transfer code must not ship until
//!   it has passed the full fault-injection suite against a device
//!   simulator and at least one real hardware run
//!   (`docs/qa/FIRMWARE_VERIFICATION.md`).

pub mod engine;
pub mod packet;

pub use engine::{EngineConfig, EngineEvent, EngineState, FailureKind, UpdateEngine};
pub use packet::{OTA_PACKET_LEN, OtaPacketError, ota_end_frame, ota_packet};
