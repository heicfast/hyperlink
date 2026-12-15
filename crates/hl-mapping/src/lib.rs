//! Input-mapping domain model (our own desktop profile format).
//!
//! The *device upload* wire encoding is spec'd separately
//! (PROTO-0007); this crate owns the user-facing data model, validation
//! and the numeric kernels (dead zones, response curves) used both by the
//! editor UI and by the output layer. Pure and property-tested.

pub mod curve;
pub mod profile;

pub use curve::{CurvePoint, apply_curve, deadzone};
pub use profile::{ControlId, MappingProfile, ProfileVersion, TouchControl};

/// Maximum number of touch controls the device storages support
/// (reference strings: "Up to 32 buttons can be added").
pub const MAX_TOUCH_CONTROLS: usize = 32;

/// Storage slot count (Storage1 HOME+A … Storage4 HOME+Y).
pub const STORAGE_SLOTS: u8 = 4;
