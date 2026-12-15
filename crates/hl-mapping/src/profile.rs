//! Mapping profile schema v1 (our own format; see ADR-0006).
//!
//! JSON-serializable, versioned, forward-migratable. The reference app
//! stores profiles as Java-serialized objects (EV-F-02) — we do not
//! reproduce that; a read-only importer is a future, separately verified
//! feature (Parity P-214 depends on the cloud pack format, not the local
//! store).

use serde::{Deserialize, Serialize};

use crate::MAX_TOUCH_CONTROLS;

/// Schema version tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProfileVersion {
    /// Schema v1.
    V1,
}

/// Stable identifier of a source control on the physical device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ControlId {
    /// Face buttons A/B/X/Y.
    Face(u8),
    /// Shoulder buttons LB/RB.
    Shoulder(u8),
    /// Triggers LT/RT.
    Trigger(u8),
    /// Sticks press L3/R3.
    StickPress(u8),
    /// D-pad direction 0..=7 (N, NE, E, ...).
    DPad(u8),
    /// System buttons (Start/Back/Sync/Guide).
    System(u8),
}

/// How a mapped control behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ButtonKind {
    /// Plain tap.
    Tap,
    /// Hold as long as the source is held.
    Hold,
    /// Toggle on each press.
    Toggle,
    /// Turbo (auto-repeat) with rate in Hz.
    Turbo {
        /// Repeat rate in Hz (1..=32 per reference constraints).
        hz: u8,
    },
    /// Key+Joy composite: button plus a virtual stick region of `range`.
    KeyJoy {
        /// Joystick effective range (reference: e.g. 500/800 presets).
        range: u16,
    },
    /// Key+View composite: button plus a look-control region.
    KeyView {
        /// View diameter (sensitivity).
        diameter: u16,
    },
    /// Recorded macro (up to 16 points; step data lives in `macro_json`).
    Macro,
    /// Sensor (gyro) coupled control.
    Sensor,
}

/// One touch control placed on the (virtual) screen area.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TouchControl {
    /// Unique id within the profile (uuid-style hex string is fine).
    pub id: String,
    /// Physical source that activates it.
    pub source: ControlId,
    /// Behaviour kind.
    pub kind: ButtonKind,
    /// Normalized centre position x in 0.0..=1.0.
    pub x: f32,
    /// Normalized centre position y in 0.0..=1.0.
    pub y: f32,
    /// Normalized diameter in 0.0..=1.0.
    pub d: f32,
    /// Macro step data when `kind == Macro` (validated JSON, our schema).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub macro_json: Option<String>,
}

/// A complete mapping profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MappingProfile {
    /// Schema version.
    pub version: ProfileVersion,
    /// Human-readable name.
    pub name: String,
    /// Device model compatibility byte (0 = any).
    pub model: u8,
    /// Storage slot this profile syncs to (1..=4, 0 = not synced).
    pub slot: u8,
    /// Touch controls.
    pub controls: Vec<TouchControl>,
}

impl Default for MappingProfile {
    fn default() -> Self {
        Self {
            version: ProfileVersion::V1,
            name: String::new(),
            model: 0,
            slot: 0,
            controls: Vec::new(),
        }
    }
}

/// Validation errors.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProfileError {
    /// Too many touch controls for a device storage.
    #[error("too many controls: {count} > {max}")]
    TooManyControls {
        /// Actual count.
        count: usize,
        /// Maximum supported.
        max: usize,
    },
    /// Control position outside the unit square.
    #[error("control {id} outside unit area")]
    OutOfArea {
        /// Offending control id.
        id: String,
    },
    /// Slot out of range.
    #[error("slot {slot} out of range 0..=4")]
    BadSlot {
        /// Offending slot.
        slot: u8,
    },
    /// Duplicate control ids.
    #[error("duplicate control id {id}")]
    DuplicateId {
        /// Offending id.
        id: String,
    },
}

impl MappingProfile {
    /// Validate invariants. Errors are ordered (first failure wins).
    ///
    /// # Errors
    /// Returns the first violated invariant as a [`ProfileError`].
    pub fn validate(&self) -> Result<(), ProfileError> {
        if self.slot > 4 {
            return Err(ProfileError::BadSlot { slot: self.slot });
        }
        if self.controls.len() > MAX_TOUCH_CONTROLS {
            return Err(ProfileError::TooManyControls {
                count: self.controls.len(),
                max: MAX_TOUCH_CONTROLS,
            });
        }
        let mut seen: Vec<&str> = Vec::with_capacity(self.controls.len());
        for c in &self.controls {
            if !(0.0..=1.0).contains(&c.x) || !(0.0..=1.0).contains(&c.y) {
                return Err(ProfileError::OutOfArea { id: c.id.clone() });
            }
            if seen.contains(&c.id.as_str()) {
                return Err(ProfileError::DuplicateId { id: c.id.clone() });
            }
            seen.push(c.id.as_str());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctrl(id: &str, x: f32, y: f32) -> TouchControl {
        TouchControl {
            id: id.to_string(),
            source: ControlId::Face(0),
            kind: ButtonKind::Tap,
            x,
            y,
            d: 0.1,
            macro_json: None,
        }
    }

    #[test]
    fn empty_profile_is_valid() {
        assert!(MappingProfile::default().validate().is_ok());
    }

    #[test]
    fn rejects_out_of_area() {
        let mut p = MappingProfile::default();
        p.controls.push(ctrl("a", 1.5, 0.5));
        assert!(matches!(p.validate(), Err(ProfileError::OutOfArea { .. })));
    }

    #[test]
    fn rejects_too_many_controls() {
        let p = MappingProfile {
            controls: (0..=MAX_TOUCH_CONTROLS)
                .map(|i| ctrl(&format!("c{i}"), 0.5, 0.5))
                .collect(),
            ..MappingProfile::default()
        };
        assert!(matches!(
            p.validate(),
            Err(ProfileError::TooManyControls { .. })
        ));
    }

    #[test]
    fn rejects_bad_slot_and_duplicate_ids() {
        let mut p = MappingProfile {
            slot: 5,
            ..MappingProfile::default()
        };
        assert!(matches!(p.validate(), Err(ProfileError::BadSlot { .. })));
        p = MappingProfile {
            slot: 1,
            controls: vec![ctrl("a", 0.5, 0.5), ctrl("a", 0.6, 0.6)],
            ..MappingProfile::default()
        };
        assert!(matches!(
            p.validate(),
            Err(ProfileError::DuplicateId { .. })
        ));
    }

    #[test]
    fn json_round_trip() {
        let mut p = MappingProfile {
            name: "test".into(),
            slot: 2,
            ..MappingProfile::default()
        };
        p.controls.push(TouchControl {
            id: "m1".into(),
            source: ControlId::Trigger(1),
            kind: ButtonKind::KeyJoy { range: 500 },
            x: 0.25,
            y: 0.75,
            d: 0.2,
            macro_json: None,
        });
        let json = serde_json::to_string(&p).expect("serializes");
        let back: MappingProfile = serde_json::from_str(&json).expect("parses");
        assert_eq!(back, p);
    }
}
