//! Virtual-output backends (desktop mapping targets; ADR-0004).
//!
//! The mobile app maps controller input to *touches*; on desktop the
//! equivalent surfaces are a virtual gamepad, keyboard/mouse injection,
//! and (where meaningful) touch injection. This crate defines the trait
//! and safety contract only — backend selection is an ADR-gated
//! milestone (`ViGEmBus` is retired/unmaintained; options under research:
//! signed virtual-HID driver, `SendInput` for KBM-only mappings).

/// Errors from an output backend.
#[derive(Debug, thiserror::Error)]
pub enum OutputError {
    /// The backend driver is not installed / not loadable.
    #[error("output driver unavailable: {0}")]
    DriverUnavailable(String),
    /// The virtual device cannot be created (slot exhaustion, perms).
    #[error("virtual device creation failed: {0}")]
    CreationFailed(String),
    /// A state update failed after the device existed (implies teardown).
    #[error("virtual device update failed: {0}")]
    UpdateFailed(String),
}

/// A complete output state to apply atomically. Units are normalized
/// (axes in −1..=1, triggers 0..=1); the backend scales to its protocol.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OutputState {
    /// 16 face/system buttons (bit set = pressed; bit layout is fixed
    /// by the backend).
    pub buttons: u16,
    /// Left stick x.
    pub lx: f32,
    /// Left stick y.
    pub ly: f32,
    /// Right stick x.
    pub rx: f32,
    /// Right stick y.
    pub ry: f32,
    /// Left trigger 0..=1.
    pub lt: f32,
    /// Right trigger 0..=1.
    pub rt: f32,
}

/// Safety contract every backend must honour (project §9 anti-footgun):
/// - All pressed buttons/keys release on drop, panic, or link loss.
/// - Construction is fallible; updates never partially apply.
pub trait VirtualDevice: Send {
    /// Apply a full state snapshot.
    ///
    /// # Errors
    /// Fails when the driver rejected the update; the device is then
    /// considered lost and must be released.
    fn update(&self, state: &OutputState) -> Result<(), OutputError>;

    /// Explicitly release everything and retire the device.
    ///
    /// # Errors
    /// Fails when the driver could not be signalled; the caller keeps
    /// retrying release on shutdown paths.
    fn release_all(&self) -> Result<(), OutputError>;
}
