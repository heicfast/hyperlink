//! Transport abstractions (ADR-0003).
//!
//! Narrow traits so higher layers never depend on a specific BLE stack
//! (`btleplug`, `WinRT`, ...). Concrete backends land with the connectivity
//! milestone; nothing here pretends to be a backend.

use std::fmt;

use uuid::Uuid;

/// Errors every transport maps into.
#[derive(Debug, thiserror::Error)]
pub enum TransportError {
    /// Adapter missing or disabled.
    #[error("bluetooth adapter unavailable")]
    AdapterUnavailable,
    /// Device went away / link lost.
    #[error("link lost")]
    LinkLost,
    /// GATT entity not found (service/characteristic).
    #[error("gatt entity not found: {0}")]
    EntityNotFound(Uuid),
    /// Write refused by the device.
    #[error("write refused")]
    WriteRefused,
    /// The operation timed out.
    #[error("timeout after {0} ms")]
    Timeout(u64),
    /// Backend-specific failure.
    #[error("backend: {0}")]
    Backend(String),
}

/// A connected link to one device.
pub trait Link: Send {
    /// Write bytes to the command characteristic (Spec: PROTO-0001).
    ///
    /// # Errors
    /// Fails when the link is down or the device refuses the write.
    fn write_command(&self, bytes: &[u8]) -> Result<(), TransportError>;

    /// Subscribe to notifications; `sink` receives decoded-length
    /// buffers. Implementations must pace writes (one outstanding
    /// request; Spec: PROTO-0005).
    ///
    /// # Errors
    /// Fails when the characteristic or its CCCD is missing.
    fn subscribe_notifications(
        &mut self,
        sink: Box<dyn Fn(Vec<u8>) + Send>,
    ) -> Result<(), TransportError>;

    /// Best-effort signal that the link is still usable.
    fn is_connected(&self) -> bool;
}

/// A discovered device advertisement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advertisement {
    /// OS-reported device identifier (platform specific).
    pub id: String,
    /// Advertised name, if present.
    pub name: Option<String>,
    /// RSSI in dBm.
    pub rssi: i8,
    /// Whether the command service UUID was seen in the advertisement.
    pub has_command_service: bool,
}

/// A transport (BLE central, …): scan + connect.
pub trait Transport: Send {
    /// Start scanning; advertisements flow through the returned iterator
    /// lazily when polled.
    ///
    /// # Errors
    /// Fails when no usable adapter is present.
    fn scan(&mut self) -> Result<Box<dyn Iterator<Item = Advertisement> + Send>, TransportError>;

    /// Stop scanning.
    ///
    /// # Errors
    /// Fails when the adapter cannot be controlled.
    fn stop_scan(&mut self) -> Result<(), TransportError>;

    /// Connect to a discovered id; yields the exclusive link.
    ///
    /// # Errors
    /// Fails when the connection attempt errors or times out.
    fn connect(&mut self, id: &str) -> Result<Box<dyn Link>, TransportError>;
}

impl fmt::Debug for dyn Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Link")
    }
}
