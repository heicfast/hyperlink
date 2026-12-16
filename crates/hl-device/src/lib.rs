//! Device identity & capability model (Spec: PROTO-0004/0005).
//!
//! Typed views of the negotiated device facts: model byte, device type,
//! storage model, vid/pid, cast capability. Populated from response
//! frames by the session layer.

use serde::{Deserialize, Serialize};

pub mod reconnect;

pub use reconnect::ReconnectPolicy;

/// Known device families (evidence EV-C-03, EV-C-06).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceFamily {
    /// Standard gamepad ("direct connection" product line).
    Gamepad,
    /// Host/Joypad family (the `is_new_2_ver == 2` branch).
    Host,
    /// CK custom-key line (second OTA flow in the reference app).
    Ck,
}

/// Vendor/product identity as reported by the device-info response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceIdentity {
    /// Vendor id string (decimal, e.g. "1001").
    pub vid: String,
    /// Product id string (e.g. "0001").
    pub pid: String,
    /// Device name (OEM-branded names appear in the wild).
    pub name: String,
    /// Firmware version string when reported.
    pub firmware: Option<String>,
}

/// Capability flags negotiated at connect time (Spec: PROTO-0005).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capabilities {
    /// Device type byte (8 = legacy payload shapes, 9 = extended).
    pub device_type: u8,
    /// Model id byte.
    pub model: u8,
    /// Storage model byte.
    pub storage_model: u8,
    /// Screen-cast mode supported (bit 0 of capability byte).
    pub cast_supported: bool,
    /// Cast X ratio byte.
    pub cast_x_ratio: u8,
    /// Cast Y ratio byte.
    pub cast_y_ratio: u8,
}

impl Default for Capabilities {
    fn default() -> Self {
        Self {
            device_type: 9,
            model: 1,
            storage_model: 0,
            cast_supported: false,
            cast_x_ratio: 0,
            cast_y_ratio: 0,
        }
    }
}

/// The complete negotiated picture of one connected device.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceInfo {
    /// Identity block.
    pub identity: DeviceIdentity,
    /// Capabilities block.
    pub capabilities: Capabilities,
    /// Product family.
    pub family: DeviceFamily,
    /// Bluetooth address (MAC) when known.
    pub address: Option<String>,
}

impl Default for DeviceInfo {
    fn default() -> Self {
        Self {
            identity: DeviceIdentity {
                vid: String::new(),
                pid: String::new(),
                name: String::new(),
                firmware: None,
            },
            capabilities: Capabilities::default(),
            family: DeviceFamily::Gamepad,
            address: None,
        }
    }
}

/// MAC prefixes with special reconnect behaviour (EV-B-08). Used by the
/// session layer's reconnect policy; kept here so tests can assert the
/// mapping without a transport.
#[must_use]
pub fn auto_reconnect_family(mac: &str) -> bool {
    mac.starts_with("98:B6:ED:")
}

/// MAC prefixes whose address must be remapped before reconnect
/// (public↔static-random translation; EV-B-08).
#[must_use]
pub fn remap_before_reconnect(mac: &str) -> bool {
    mac.starts_with("98:B6:EC:")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_prefix_routing() {
        assert!(auto_reconnect_family("98:B6:ED:11:22:33"));
        assert!(!auto_reconnect_family("98:B6:EC:11:22:33"));
        assert!(remap_before_reconnect("98:B6:EC:11:22:33"));
        assert!(!remap_before_reconnect("AA:BB:CC:11:22:33"));
    }
}
