//! Transport abstractions (ADR-0003).
//!
//! Narrow async traits so higher layers never depend on a specific BLE
//! stack (`btleplug`, `WinRT`, ...). The `ble` feature adds the
//! btleplug-backed central (ADR-0003); the deterministic simulator link
//! lives in `hl-app-core`.

use thiserror::Error;
use uuid::Uuid;

/// Notification feed handed to the session layer.
pub type NotificationRx = tokio::sync::mpsc::Receiver<Vec<u8>>;

/// Errors every transport maps into.
#[derive(Debug, Error)]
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

/// A connected link to one device (Spec: PROTO-0001).
#[async_trait::async_trait]
pub trait Link: Send + Sync {
    /// Write wire bytes to the command characteristic. Implementations
    /// must pace writes (one outstanding request; Spec: PROTO-0005).
    ///
    /// # Errors
    /// Fails when the link is down or the device refuses the write.
    async fn write_command(&self, bytes: &[u8]) -> Result<(), TransportError>;

    /// Subscribe to notifications on the command characteristic; the
    /// returned receiver yields raw wire frames.
    ///
    /// # Errors
    /// Fails when the characteristic or its CCCD is missing.
    async fn subscribe_notifications(&mut self) -> Result<NotificationRx, TransportError>;

    /// Best-effort signal that the link is still usable.
    async fn is_connected(&self) -> bool;
}

/// A discovered device advertisement (Spec: PROTO-0001).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advertisement {
    /// OS-reported device identifier (platform specific).
    pub id: String,
    /// Advertised name, if present.
    pub name: Option<String>,
    /// RSSI in dBm, when the platform exposes it.
    pub rssi: Option<i8>,
    /// Whether the command service UUID was seen in the advertisement.
    pub has_command_service: bool,
}

/// A transport (BLE central, ...): scan + connect.
#[async_trait::async_trait]
pub trait Transport: Send {
    /// Start scanning, filtered by the `KeyLinker` command service
    /// (Spec: PROTO-0001).
    ///
    /// # Errors
    /// Fails when no usable adapter is present.
    async fn start_scan(&mut self) -> Result<(), TransportError>;

    /// Stop scanning.
    ///
    /// # Errors
    /// Fails when the adapter cannot be controlled.
    async fn stop_scan(&mut self) -> Result<(), TransportError>;

    /// Snapshot of devices discovered since the last call.
    ///
    /// # Errors
    /// Fails when the adapter cannot be queried.
    async fn discovered(&mut self) -> Result<Vec<Advertisement>, TransportError>;

    /// Connect to a discovered id; yields the exclusive link.
    ///
    /// # Errors
    /// Fails when the connection attempt errors or times out.
    async fn connect(&mut self, id: &str) -> Result<Box<dyn Link>, TransportError>;
}

/// btleplug-backed BLE central (ADR-0003). Enabled via the `ble` feature.
#[cfg(feature = "ble")]
pub mod ble;

#[cfg(feature = "ble")]
pub use ble::BleCentral;
