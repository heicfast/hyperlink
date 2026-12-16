//! CK layout wire records (reference `bean/ButtonBean.java`).
//!
//! Every CK touch control round-trips through these record formats:
//! the editor reads a button map (5-byte records via cmd `0x98`),
//! per-button 3D/rocker geometry (8 bytes via cmd `0x9A`), turbo data
//! (3 bytes via `0xA5`), slide-screen data (8 bytes via `0xA6`) and
//! macro data (header + per-point records via `0xA7`). Coordinates are
//! 12-bit values packed little-endian across byte pairs, with `x`
//! clamped to `0..=1200` and `y` to `0..=2200` (the device screen
//! space).
//!
//! Evidence: `ButtonBean.getButtonByteData`/`setButtonByteData`,
//! `get3DByteData`/`set3DByteData`, `getToobleData`/`setToobleData`,
//! `getSlideScreenData`/`setSlideScreenData`,
//! `getMacroPointXY`/`setMacroXYandTime`,
//! `getMacroData0to13`/`setMacro0to13Data`, `getMacroData5`.

/// Device screen-space X bound (inclusive).
pub const MAX_X: u16 = 1200;
/// Device screen-space Y bound (inclusive).
pub const MAX_Y: u16 = 2200;
/// Default rocker radius the reference substitutes for zero
/// (`ItemTouchHelper.Callback.DEFAULT_SWIPE_ANIMATION_DURATION`).
pub const DEFAULT_ROCKER_RADIUS: u16 = 250;
/// Half-extent the reference uses for view-button geometry.
const VIEW_EXTENT: u16 = 550;
/// Wait/duration values the reference substitutes for zero in macro
/// records.
const MACRO_TIME_FLOOR: u8 = 4;

/// Clamp into the device coordinate space (negative → 0, above
/// `max` → `max`).
fn clamp_coord(v: i32, max: u16) -> u16 {
    u16::try_from(v.clamp(0, i32::from(max))).unwrap_or(max)
}

/// Pack two 12-bit values the way every CK record does (evidence
/// `getButtonByteData`): `[v1 low 8][v2 low 4 | v1 high 4][v2 high 8]`
/// — value 1 splits 8+4 (low nibble of the middle byte holds its high
/// bits), value 2 splits 4+8 (high nibble of the middle byte holds
/// its low bits).
#[allow(clippy::cast_possible_truncation)] // masks keep every value in u8 range
const fn pack_pair(v1: u16, v2: u16) -> (u8, u8, u8) {
    (
        (v1 & 0xFF) as u8,
        (((v2 & 0x0F) << 4) | ((v1 >> 8) & 0x0F)) as u8,
        (v2 >> 4) as u8,
    )
}

/// Unpack `[b2][b3][b4]` packed by [`pack_pair`].
const fn unpack_pair(b2: u8, b3: u8, b4: u8) -> (u16, u16) {
    (
        (b2 as u16) | (((b3 & 0x0F) as u16) << 8),
        ((b3 >> 4) as u16) | ((b4 as u16) << 4),
    )
}

/// Button ids the reference classifies as rocker axes
/// (`ButtonBean.isRocker`).
pub const ROCKER_BUTTONS: [u8; 3] = [18, 19, 27];
/// Button ids the reference classifies as view/3D controls
/// (`ButtonBean.isView`).
pub const VIEW_BUTTONS: [u8; 4] = [146, 147, 155, 220];
/// Button ids that carry 3D geometry (`ButtonBean.has3D`).
pub const BUTTONS_WITH_3D: [u8; 6] = [18, 146, 19, 147, 27, 155];

/// Whether the id is a rocker axis button (evidence `isRocker`).
#[must_use]
pub fn is_rocker_button(id: u8) -> bool {
    ROCKER_BUTTONS.contains(&id)
}

/// Whether the id is a view/3D button (evidence `isView`, incl. 220).
#[must_use]
pub fn is_view_button(id: u8) -> bool {
    VIEW_BUTTONS.contains(&id)
}

/// One mapped button: the 5-byte record exchanged via cmd `0x98`.
///
/// Wire layout (evidence `getButtonByteData`):
/// `[buttonOne][buttonTwo][x low 8][y low 4 | x high 4][y high 8]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonRecord {
    /// First bound physical button id (the reference sorts both
    /// non-zero ids descending into one/two).
    pub button_one: u8,
    /// Second bound physical button id (0 = single).
    pub button_two: u8,
    /// Center X in device space (`0..=1200`).
    pub x: u16,
    /// Center Y in device space (`0..=2200`).
    pub y: u16,
}

impl ButtonRecord {
    /// Encode to the 5-byte wire record.
    #[must_use]
    pub fn encode(&self) -> [u8; 5] {
        let x = clamp_coord(i32::from(self.x), MAX_X);
        let y = clamp_coord(i32::from(self.y), MAX_Y);
        let (xlo, mid, yhi) = pack_pair(x, y);
        [self.button_one, self.button_two, xlo, mid, yhi]
    }

    /// Decode a 5-byte wire record (evidence `setButtonByteData`).
    ///
    /// # Errors
    /// [`LayoutError::WrongRecordLength`] when `bytes` is not 5 long.
    pub fn decode(bytes: &[u8]) -> Result<Self, LayoutError> {
        let [btn_a, btn_b, xlo, mid, yhi] = bytes else {
            return Err(LayoutError::WrongRecordLength {
                expected: 5,
                got: bytes.len(),
            });
        };
        // The reference sorts both-nonzero ids so the LARGER id becomes
        // button one (its decode assigns min to two, max to one).
        let (one, two) = match (*btn_a, *btn_b) {
            (0, 0) => (0, 0),
            (0, b2) => (b2, 0),
            (a1, 0) => (a1, 0),
            (a1, b2) => (a1.max(b2), a1.min(b2)),
        };
        let (x, y) = unpack_pair(*xlo, *mid, *yhi);
        Ok(Self {
            button_one: one,
            button_two: two,
            x,
            y,
        })
    }

    /// Whether exactly one physical button is bound (evidence
    /// `isSingleButton`).
    #[must_use]
    pub fn is_single(&self) -> bool {
        (self.button_one != 0 && self.button_two == 0)
            || (self.button_one == 0 && self.button_two != 0)
    }
}

/// Per-button 3D/rocker geometry: the 8-byte record exchanged via cmd
/// `0x9A`.
///
/// Wire layout (evidence `get3DByteData`): `[idx|128][sensitivity]
/// [bottom low 8][top low 4 | bottom high 4][top high 8]
/// [left low 8][right low 4 | left high 4][right high 8]` where
/// `bottom = x - radius`, `top = x + radius`, `left = y - radius`,
/// `right = y + radius` (clamped into device space).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button3DRecord {
    /// Button index (`0..=31`; the record's first byte is `idx | 128`).
    pub index: u8,
    /// Rocker sensitivity (default 32 in the reference bean).
    pub sensitivity: u8,
    /// Center X.
    pub x: u16,
    /// Center Y.
    pub y: u16,
    /// Rocker radius.
    pub radius: u16,
}

impl Button3DRecord {
    /// Encode to the 8-byte wire record (evidence `get3DByteData`,
    /// including the view-button mirrored geometry for view buttons —
    /// the caller passes `view_button` when the bound id is a view
    /// control, per `isView() && isSingleButton()`).
    #[must_use]
    pub fn encode(&self, view_button: bool) -> [u8; 8] {
        let x = i32::from(clamp_coord(i32::from(self.x), MAX_X));
        let y = i32::from(clamp_coord(i32::from(self.y), MAX_Y));
        let radius = if self.radius == 0 {
            DEFAULT_ROCKER_RADIUS
        } else {
            self.radius
        };
        let (bottom, top, left, right) = if view_button {
            (
                clamp_coord((i32::from(MAX_X) - x) - i32::from(VIEW_EXTENT), MAX_X),
                if (i32::from(MAX_X) - x) - i32::from(VIEW_EXTENT) < 0 {
                    MAX_X
                } else {
                    clamp_coord(
                        i32::from(MAX_X) - ((i32::from(MAX_X) - x) - i32::from(VIEW_EXTENT)),
                        MAX_X,
                    )
                },
                clamp_coord(y - i32::from(VIEW_EXTENT), MAX_Y),
                clamp_coord(y + i32::from(VIEW_EXTENT), MAX_Y),
            )
        } else {
            (
                clamp_coord(x - i32::from(radius), MAX_X),
                clamp_coord(x + i32::from(radius), MAX_X),
                clamp_coord(y - i32::from(radius), MAX_Y),
                clamp_coord(y + i32::from(radius), MAX_Y),
            )
        };
        let (blo, bmid, thi) = pack_pair(bottom, top);
        let (llo, lmid, rhi) = pack_pair(left, right);
        [
            self.index | 128,
            self.sensitivity,
            blo,
            bmid,
            thi,
            llo,
            lmid,
            rhi,
        ]
    }

    /// Decode an 8-byte wire record (evidence `set3DByteData`).
    ///
    /// # Errors
    /// [`LayoutError::WrongRecordLength`] when `bytes` is not 8 long.
    pub fn decode(bytes: &[u8]) -> Result<Self, LayoutError> {
        let [head, sens, blo, bmid, thi, llo, lmid, rhi] = bytes else {
            return Err(LayoutError::WrongRecordLength {
                expected: 8,
                got: bytes.len(),
            });
        };
        let (bottom, top) = unpack_pair(*blo, *bmid, *thi);
        let (left, right) = unpack_pair(*llo, *lmid, *rhi);
        // The record's first byte is `index | 128`.
        let index = head & 0x7F;
        let x = i32::midpoint(i32::from(top), i32::from(bottom));
        let y = i32::midpoint(i32::from(right), i32::from(left));
        // Radius derivation per the reference decode, including its
        // clamp-edge corrections.
        let mut r_right = i32::from(right) - y;
        let mut r_top = i32::from(top) - x;
        if left == 0 {
            r_right = i32::from(right) - y;
        }
        if right == MAX_Y {
            r_right = y - i32::from(left);
        }
        if bottom == 0 {
            r_top = i32::from(top) - x;
        }
        if top == MAX_X {
            r_top = x - i32::from(bottom);
        }
        let radius = u16::try_from(r_right.max(r_top).max(0)).unwrap_or(0);
        Ok(Self {
            index,
            sensitivity: *sens,
            x: u16::try_from(x).unwrap_or(0),
            y: u16::try_from(y).unwrap_or(0),
            radius,
        })
    }
}

/// Turbo ("tooble" in the reference) data: the 3-byte record via cmd
/// `0xA5`.
///
/// Wire layout (evidence `getToobleData`):
/// `[has<<7 | idx low 7][keepTime][intervalTime]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurboRecord {
    /// Button index (`0..=31`, low 7 bits).
    pub index: u8,
    /// Whether turbo is enabled for the button.
    pub enabled: bool,
    /// Keep time.
    pub keep_time: u8,
    /// Interval time.
    pub interval_time: u8,
}

impl TurboRecord {
    /// Encode to the 3-byte wire record.
    #[must_use]
    pub fn encode(&self) -> [u8; 3] {
        let head = u8::from(self.enabled) << 7 | (self.index & 0x7F);
        [head, self.keep_time, self.interval_time]
    }

    /// Decode a 3-byte wire record (evidence `setToobleData`).
    ///
    /// # Errors
    /// [`LayoutError::WrongRecordLength`] when `bytes` is not 3 long.
    pub fn decode(bytes: &[u8]) -> Result<Self, LayoutError> {
        let [head, keep, interval] = bytes else {
            return Err(LayoutError::WrongRecordLength {
                expected: 3,
                got: bytes.len(),
            });
        };
        Ok(Self {
            index: head & 0x7F,
            enabled: head & 0x80 != 0,
            keep_time: *keep,
            interval_time: *interval,
        })
    }
}

/// Press-gun data: the 3-byte record (same shape as turbo; evidence
/// `getPressGunData`/`setPressGunData`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PressGunRecord {
    /// Button index (`0..=31`, low 7 bits).
    pub index: u8,
    /// Whether the press gun is enabled.
    pub enabled: bool,
    /// Intensity.
    pub intensity: u8,
    /// Frequency.
    pub frequency: u8,
}

impl PressGunRecord {
    /// Encode to the 3-byte wire record.
    #[must_use]
    pub fn encode(&self) -> [u8; 3] {
        let head = u8::from(self.enabled) << 7 | (self.index & 0x7F);
        [head, self.intensity, self.frequency]
    }

    /// Decode a 3-byte wire record.
    ///
    /// # Errors
    /// [`LayoutError::WrongRecordLength`] when `bytes` is not 3 long.
    pub fn decode(bytes: &[u8]) -> Result<Self, LayoutError> {
        let [head, intensity, frequency] = bytes else {
            return Err(LayoutError::WrongRecordLength {
                expected: 3,
                got: bytes.len(),
            });
        };
        Ok(Self {
            index: head & 0x7F,
            enabled: head & 0x80 != 0,
            intensity: *intensity,
            frequency: *frequency,
        })
    }
}

/// Slide-screen data: the 8-byte record via cmd `0xA6`.
///
/// Wire layout (evidence `getSlideScreenData`):
/// `[has<<7 | repeat<<6 | sync<<5 | idx low 5][wait1][dur1][wait2]
/// [dur2][x2 low 8][y2 low 4 | x2 high 4][y2 high 8]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlideScreenRecord {
    /// Button index (`0..=31`).
    pub index: u8,
    /// Whether slide-screen is enabled.
    pub enabled: bool,
    /// Repeat flag.
    pub repeat: bool,
    /// Synchronization flag.
    pub synchronization: bool,
    /// First wait time.
    pub wait_time1: u8,
    /// First duration time.
    pub duration_time1: u8,
    /// Second wait time.
    pub wait_time2: u8,
    /// Second duration time.
    pub duration_time2: u8,
    /// Second point X.
    pub x2: u16,
    /// Second point Y.
    pub y2: u16,
}

impl SlideScreenRecord {
    /// Encode to the 8-byte wire record.
    #[must_use]
    pub fn encode(&self) -> [u8; 8] {
        let head = u8::from(self.enabled) << 7
            | u8::from(self.repeat) << 6
            | u8::from(self.synchronization) << 5
            | (self.index & 0x1F);
        let x2 = clamp_coord(i32::from(self.x2), MAX_X);
        let y2 = clamp_coord(i32::from(self.y2), MAX_Y);
        let (xlo, mid, yhi) = pack_pair(x2, y2);
        [
            head,
            self.wait_time1,
            self.duration_time1,
            self.wait_time2,
            self.duration_time2,
            xlo,
            mid,
            yhi,
        ]
    }

    /// Decode an 8-byte wire record (evidence `setSlideScreenData`).
    ///
    /// # Errors
    /// [`LayoutError::WrongRecordLength`] when `bytes` is not 8 long.
    pub fn decode(bytes: &[u8]) -> Result<Self, LayoutError> {
        let [head, w1, d1, w2, d2, xlo, mid, yhi] = bytes else {
            return Err(LayoutError::WrongRecordLength {
                expected: 8,
                got: bytes.len(),
            });
        };
        let (x2, y2) = unpack_pair(*xlo, *mid, *yhi);
        Ok(Self {
            index: head & 0x1F,
            enabled: head & 0x80 != 0,
            repeat: head & 0x40 != 0,
            synchronization: head & 0x20 != 0,
            wait_time1: *w1,
            duration_time1: *d1,
            wait_time2: *w2,
            duration_time2: *d2,
            x2,
            y2,
        })
    }
}

/// One macro point: the 5-byte record via cmd `0xA7` per point
/// (evidence `getMacroPointXY`/`setMacroXYandTime`).
///
/// Wire layout: `[wait][duration][x low 8][y low 4 | x high 4]
/// [y high 8]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroPoint {
    /// Wait time (the reference substitutes 4 for zero on encode).
    pub wait_time: u8,
    /// Duration time (the reference substitutes 4 for zero on encode).
    pub duration_time: u8,
    /// Touch X.
    pub x: u16,
    /// Touch Y.
    pub y: u16,
}

impl MacroPoint {
    /// Encode to the 5-byte wire record.
    #[must_use]
    pub fn encode(&self) -> [u8; 5] {
        let wait = if self.wait_time == 0 {
            MACRO_TIME_FLOOR
        } else {
            self.wait_time
        };
        let duration = if self.duration_time == 0 {
            MACRO_TIME_FLOOR
        } else {
            self.duration_time
        };
        let x = clamp_coord(i32::from(self.x), MAX_X);
        let y = clamp_coord(i32::from(self.y), MAX_Y);
        let (xlo, mid, yhi) = pack_pair(x, y);
        [wait, duration, xlo, mid, yhi]
    }

    /// Decode a 5-byte wire record.
    ///
    /// # Errors
    /// [`LayoutError::WrongRecordLength`] when `bytes` is not 5 long.
    pub fn decode(bytes: &[u8]) -> Result<Self, LayoutError> {
        let [w, d, xlo, mid, yhi] = bytes else {
            return Err(LayoutError::WrongRecordLength {
                expected: 5,
                got: bytes.len(),
            });
        };
        Ok(Self {
            wait_time: *w,
            duration_time: *d,
            x: unpack_pair(*xlo, *mid, *yhi).0,
            y: unpack_pair(*xlo, *mid, *yhi).1,
        })
    }
}

/// Macro slot header flags (the first byte of the 13-byte macro
/// header; evidence `getMacroData0to13`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroHeader {
    /// Button index (`0..=31`).
    pub index: u8,
    /// Whether a macro is bound.
    pub has_macro: bool,
    /// Whether the macro repeats.
    pub repeat: bool,
    /// Whether the macro synchronises with the button press.
    pub synchronization: bool,
    /// Per-point flags (up to 16; repeat + rock bindings).
    pub points: Vec<MacroPointFlags>,
}

/// Per-point macro flags carried in the header's bit planes
/// (evidence `setMacro0to13Data`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MacroPointFlags {
    /// The point repeats.
    pub repeat: bool,
    /// Bound to the left rocker.
    pub left_rock: bool,
    /// Bound to the right rocker.
    pub right_rock: bool,
}

/// Bit index of the repeat flag for point `i` inside the header's
/// repeat bit planes (bytes 3–4, LSB-first per plane; evidence
/// `setMacro0to13Data` `strArr`/`strArr2`).
fn repeat_bit(i: usize) -> Option<(usize, u8)> {
    if i < 8 {
        Some((3, u8::try_from(i).unwrap_or(0)))
    } else if i < 16 {
        Some((4, u8::try_from(i - 8).unwrap_or(0)))
    } else {
        None
    }
}

/// Rock-binding bits: point `i`'s flags live in header byte `5 + i/2`;
/// even points use bits 0/1 (right/left), odd points bits 4/5
/// (evidence `setMacro0to13Data` `strArr3`/`strArr4`).
fn rock_byte_bit(i: usize) -> Option<(usize, u8, u8)> {
    if i < 16 {
        let byte = 5 + i / 2;
        if i.is_multiple_of(2) {
            Some((byte, 0, 1)) // (byte, right bit, left bit)
        } else {
            Some((byte, 4, 5))
        }
    } else {
        None
    }
}

impl MacroHeader {
    /// The macro header's 13-byte wire record (evidence
    /// `getMacroData0to13`; times floored to 4, per-point flags
    /// packed per the decoder's bit layout).
    #[must_use]
    pub fn encode(&self, first_wait: u8, first_duration: u8) -> [u8; 13] {
        let mut out = [0u8; 13];
        out[0] = u8::from(self.has_macro) << 7
            | u8::from(self.repeat) << 6
            | u8::from(self.synchronization) << 5
            | (self.index & 0x1F);
        out[1] = if first_wait == 0 {
            MACRO_TIME_FLOOR
        } else {
            first_wait
        };
        out[2] = if first_duration == 0 {
            MACRO_TIME_FLOOR
        } else {
            first_duration
        };
        for (i, p) in self.points.iter().enumerate().take(16) {
            if let Some((byte, bit)) = repeat_bit(i)
                && let Some(slot) = out.get_mut(byte)
            {
                *slot |= u8::from(p.repeat) << bit;
            }
            if let Some((byte, rbit, lbit)) = rock_byte_bit(i)
                && let Some(slot) = out.get_mut(byte)
            {
                *slot |= u8::from(p.right_rock) << rbit;
                *slot |= u8::from(p.left_rock) << lbit;
            }
        }
        out
    }

    /// Decode a 13-byte macro header (evidence
    /// `setMacro0to13Data`, which also receives the point count and
    /// the release-trigger flag out of band).
    ///
    /// # Errors
    /// [`LayoutError::WrongRecordLength`] when `bytes` is not 13 long.
    pub fn decode(bytes: &[u8]) -> Result<Self, LayoutError> {
        let [head, wait, dur, r0, r1, k0, k1, k2, k3, k4, k5, k6, k7] = bytes else {
            return Err(LayoutError::WrongRecordLength {
                expected: 13,
                got: bytes.len(),
            });
        };
        let _ = (wait, dur, r0, r1, k0, k1, k2, k3, k4, k5, k6, k7);
        let mut points = Vec::new();
        for i in 0..16 {
            let repeat = repeat_bit(i)
                .is_some_and(|(byte, bit)| bytes.get(byte).is_some_and(|b| b >> bit & 1 == 1));
            let (right, left) = rock_byte_bit(i).map_or((false, false), |(byte, rbit, lbit)| {
                let b = bytes.get(byte).copied().unwrap_or(0);
                (b >> rbit & 1 == 1, b >> lbit & 1 == 1)
            });
            points.push(MacroPointFlags {
                repeat,
                left_rock: left,
                right_rock: right,
            });
        }
        Ok(Self {
            index: head & 0x1F,
            has_macro: head & 0x80 != 0,
            repeat: head & 0x40 != 0,
            synchronization: head & 0x20 != 0,
            points,
        })
    }
}

/// The macro count byte closing a macro slot read (evidence
/// `getMacroData5`): `[1000 if release-trigger][count-1 low 4]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroCount {
    /// Number of macro points.
    pub count: u8,
    /// Whether the macro triggers on release.
    pub release_trigger: bool,
}

impl MacroCount {
    /// Encode to the wire byte.
    #[must_use]
    pub fn encode(&self) -> u8 {
        u8::from(self.release_trigger) << 7 | ((self.count.saturating_sub(1)) & 0x0F)
    }

    /// Decode a wire byte.
    #[must_use]
    pub fn decode(byte: u8) -> Self {
        Self {
            count: (byte & 0x0F) + 1,
            release_trigger: byte & 0x80 != 0,
        }
    }
}

/// Errors decoding CK layout records.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LayoutError {
    /// A record arrived with the wrong byte length.
    #[error("wrong record length: expected {expected}, got {got}")]
    WrongRecordLength {
        /// Expected byte length.
        expected: usize,
        /// Actual byte length.
        got: usize,
    },
}

#[cfg(test)]
#[allow(clippy::panic, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn button_record_round_trip() {
        let r = ButtonRecord {
            button_one: 18,
            button_two: 0,
            x: 600,
            y: 1100,
        };
        let b = r.encode();
        // x = 600 = 0x258: low 8 = 0x58, high 4 = 0x2 (low nibble of the
        // middle byte); y = 1100 = 0x44C: low 4 = 0xC (high nibble of
        // the middle byte), high 8 = 0x44.
        assert_eq!(b[2], 0x58);
        assert_eq!(b[3] & 0x0F, 0x02);
        assert_eq!(b[3] >> 4, 0x0C);
        assert_eq!(b[4], 0x44);
        let back = ButtonRecord::decode(&b).expect("decodes");
        assert_eq!(back, r);
    }

    #[test]
    fn button_record_sorts_both_ids_descending() {
        // Reference decode: both non-zero -> buttonOne = max, two = min.
        let back = ButtonRecord::decode(&[5, 9, 0, 0, 0]).expect("decodes");
        assert_eq!(back.button_one, 9);
        assert_eq!(back.button_two, 5);
    }

    #[test]
    fn button_record_extremes() {
        let r = ButtonRecord {
            button_one: 1,
            button_two: 2,
            x: 1200,
            y: 2200,
        };
        // The reference decode sorts both-nonzero ids descending
        // (larger becomes button one) — evidence `setButtonByteData`.
        let back = ButtonRecord::decode(&r.encode()).expect("d");
        assert_eq!(back.button_one, 2);
        assert_eq!(back.button_two, 1);
        assert_eq!(back.x, 1200);
        assert_eq!(back.y, 2200);
        let r2 = ButtonRecord {
            button_one: 3,
            button_two: 0,
            x: 0,
            y: 0,
        };
        assert_eq!(ButtonRecord::decode(&r2.encode()).expect("d"), r2);
    }

    #[test]
    fn button_3d_round_trip() {
        let r = Button3DRecord {
            index: 3,
            sensitivity: 32,
            x: 600,
            y: 1100,
            radius: 250,
        };
        let back = Button3DRecord::decode(&r.encode(false)).expect("decodes");
        assert_eq!(back, r);
    }

    #[test]
    fn button_3d_header_byte_has_128() {
        let r = Button3DRecord {
            index: 3,
            sensitivity: 32,
            x: 600,
            y: 1100,
            radius: 250,
        };
        let b = r.encode(false);
        assert_eq!(b[0], 128 + 3);
    }

    #[test]
    fn button_3d_zero_radius_defaults_to_250() {
        let r = Button3DRecord {
            index: 0,
            sensitivity: 32,
            x: 600,
            y: 1100,
            radius: 0,
        };
        let back = Button3DRecord::decode(&r.encode(false)).expect("decodes");
        assert_eq!(back.radius, DEFAULT_ROCKER_RADIUS);
    }

    #[test]
    fn turbo_and_press_gun_round_trip() {
        let t = TurboRecord {
            index: 7,
            enabled: true,
            keep_time: 40,
            interval_time: 10,
        };
        assert_eq!(TurboRecord::decode(&t.encode()).expect("d"), t);
        assert_eq!(t.encode()[0], 0x87);
        let p = PressGunRecord {
            index: 31,
            enabled: true,
            intensity: 5,
            frequency: 60,
        };
        assert_eq!(PressGunRecord::decode(&p.encode()).expect("d"), p);
    }

    #[test]
    fn slide_screen_round_trip() {
        let s = SlideScreenRecord {
            index: 9,
            enabled: true,
            repeat: true,
            synchronization: false,
            wait_time1: 10,
            duration_time1: 20,
            wait_time2: 30,
            duration_time2: 40,
            x2: 1000,
            y2: 2000,
        };
        let back = SlideScreenRecord::decode(&s.encode()).expect("decodes");
        assert_eq!(back, s);
        assert_eq!(s.encode()[0], 0xC9);
    }

    #[test]
    fn macro_point_round_trip_and_time_floor() {
        let p = MacroPoint {
            wait_time: 0,
            duration_time: 0,
            x: 100,
            y: 200,
        };
        let b = p.encode();
        assert_eq!(b[0], MACRO_TIME_FLOOR);
        assert_eq!(b[1], MACRO_TIME_FLOOR);
        let q = MacroPoint {
            wait_time: MACRO_TIME_FLOOR,
            duration_time: MACRO_TIME_FLOOR,
            x: 100,
            y: 200,
        };
        assert_eq!(MacroPoint::decode(&b).expect("d"), q);
    }

    #[test]
    fn macro_header_round_trip() {
        let p0 = MacroPointFlags {
            repeat: true,
            left_rock: false,
            right_rock: true,
        };
        let p1 = MacroPointFlags {
            repeat: false,
            left_rock: true,
            right_rock: false,
        };
        let p9 = MacroPointFlags {
            repeat: true,
            left_rock: true,
            right_rock: true,
        };
        let mut points = vec![MacroPointFlags::default(); 16];
        if let Some(slot) = points.get_mut(0) {
            *slot = p0;
        }
        if let Some(slot) = points.get_mut(1) {
            *slot = p1;
        }
        if let Some(slot) = points.get_mut(9) {
            *slot = p9;
        }
        let h = MacroHeader {
            index: 5,
            has_macro: true,
            repeat: false,
            synchronization: true,
            points,
        };
        let b = h.encode(6, 7);
        assert_eq!(b[0], 0x80 | 0x20 | 5);
        assert_eq!(b[1], 6);
        assert_eq!(b[2], 7);
        let back = MacroHeader::decode(&b).expect("decodes");
        assert_eq!(back, h);
    }

    #[test]
    fn macro_header_bit_layout() {
        // Point 0: repeat -> byte3 bit0; right rock -> byte5 bit0;
        // left rock -> byte5 bit1. Point 1: right -> byte5 bit4,
        // left -> byte5 bit5.
        let mut points = vec![MacroPointFlags::default(); 16];
        if let Some(p) = points.first_mut() {
            p.right_rock = true;
        }
        if let Some(p) = points.get_mut(1) {
            p.left_rock = true;
        }
        let h = MacroHeader {
            index: 0,
            has_macro: true,
            repeat: false,
            synchronization: false,
            points,
        };
        let b = h.encode(4, 4);
        assert_eq!(b[5] & 0x01, 1);
        assert_eq!(b[5] & 0x20, 0x20);
        assert_eq!(b[3], 0);
    }

    #[test]
    fn macro_count_byte() {
        let c = MacroCount {
            count: 5,
            release_trigger: true,
        };
        assert_eq!(c.encode(), 0x80 | 4);
        assert_eq!(MacroCount::decode(c.encode()), c);
        assert_eq!(
            MacroCount::decode(0x03),
            MacroCount {
                count: 4,
                release_trigger: false
            }
        );
    }

    #[test]
    fn button_classification() {
        assert!(is_rocker_button(18));
        assert!(is_rocker_button(19));
        assert!(is_rocker_button(27));
        assert!(!is_rocker_button(146));
        assert!(is_view_button(146));
        assert!(is_view_button(220));
        assert!(!is_view_button(18));
    }
}
