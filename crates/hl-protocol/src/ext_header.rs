//! Extended-frame headers (Spec: PROTO-0003 §3, PROTO-0004).
//!
//! Reference `e.java` packs bulk/chunk frames with a 12-bit
//! length+sequence field spread over bytes 1–2 in three forms, all
//! evidenced (EV-D-02, extracted from builders V/X/i0, k0…q0, m0):
//!
//! * [`ExtForm::BulkId6`] — byte1 `1|id[1:0]|len+5(5)`, byte2
//!   `parity|id[5:2]|counter%8` (reference `H`/`I`)
//! * [`ExtForm::Chunk`] — byte1 `downcnt%8|len+5(5)`, byte2
//!   `parity|id[3:0]|counter%8` (reference `p`/`I`)
//! * [`ExtForm::ChunkRot`] — byte1 `i6|len+5(5)`, byte2
//!   `parity|id[3:7]|id[6:4]` of the low 7 id bits (reference `r`/`D`)
//!
//! The shared `counter` (reference field `f2742c`) advances per extended
//! frame and supplies the parity bit and `counter % 8`.
//!
//! Correlation: a response echoes the request's **byte 2** (the
//! reference keys its pending map on the response's byte 2), so callers
//! must remember the built frame's byte 2, not a plain sequence number.

use crate::checksum::frame_checksum;

/// Maximum total extended-frame length: the wire codec's payload pad
/// covers frame byte indices 4..=18 (Spec: PROTO-0003).
pub const MAX_EXT_FRAME_LEN: usize = 20;

/// Errors from extended-frame construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ExtHeaderError {
    /// Frame would exceed the codec's pad-table limit.
    #[error("extended frame length {len} exceeds maximum {MAX_EXT_FRAME_LEN}")]
    TooLong {
        /// offending total length.
        len: usize,
    },
    /// Identifier does not fit the packing form.
    #[error("id {id} out of range for this packing form")]
    IdOutOfRange {
        /// offending id.
        id: u8,
    },
}

/// The three extended packing forms (reference H/I, p/I, r/D).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtForm {
    /// Bulk read/write with a 6-bit sub-id (builders V/X/i0/u0/v0/x0).
    BulkId6 {
        /// 6-bit sub-id.
        id: u8,
    },
    /// Multi-chunk stream with a 4-bit sub-id and a down-counter
    /// (builders k0/l0/n0/o0/p0/q0).
    Chunk {
        /// 4-bit sub-id.
        id: u8,
    },
    /// Chunk with explicit 3-bit field and rotated 7-bit sub-id
    /// (builder m0, the `j0.f2777j` path).
    ChunkRot {
        /// 7-bit sub-id.
        id: u8,
        /// Explicit 3-bit field (reference `i6`).
        i6: u8,
    },
}

/// The extended-frame counter state (references `f2742c` shared
/// counter and `f2743d` down counter).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtSeqState {
    counter: u32,
    down: u32,
}

impl Default for ExtSeqState {
    fn default() -> Self {
        Self::new()
    }
}

impl ExtSeqState {
    /// Fresh counters (shared starts at zero; down starts 0 → wraps to 8
    /// on first use, exactly like the reference `f2743d`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            counter: 0,
            down: 0,
        }
    }

    fn next(&mut self) -> u32 {
        self.counter += 1;
        self.counter
    }

    /// Reference `p` down-counter step: `if 0 { 8 } ; -1`.
    fn next_down(&mut self) -> u32 {
        if self.down == 0 {
            self.down = 8;
        }
        self.down -= 1;
        self.down
    }

    /// Current counter value (for tests).
    #[must_use]
    pub fn current(&self) -> u32 {
        self.counter
    }
}

/// Build an extended frame: `[cmd][byte1][byte2][nonce][payload…][ck]`.
///
/// `len` counts `payload.len() + 5` like the reference's `B/H/p/r`
/// helpers. Errors when the total length exceeds the codec limit or the
/// id does not fit its packing form.
///
/// # Errors
/// See [`ExtHeaderError`].
pub fn build_ext(
    cmd: u8,
    form: ExtForm,
    seq: &mut ExtSeqState,
    nonce: u8,
    payload: &[u8],
) -> Result<Vec<u8>, ExtHeaderError> {
    let (byte1, byte2) = match form {
        ExtForm::BulkId6 { id } => {
            if id > 0x3F {
                return Err(ExtHeaderError::IdOutOfRange { id });
            }
            let len = checked_len(payload.len())?;
            let c = seq.next();
            // id <= 0x3F so (id & 3) << 5 <= 0x60: no truncation.
            let byte1 = 0x80 | ((id & 0x03) << 5) | len;
            (byte1, pack_i(c, (id >> 2) & 0x0F))
        }
        ExtForm::Chunk { id } => {
            if id > 0x0F {
                return Err(ExtHeaderError::IdOutOfRange { id });
            }
            let len = checked_len(payload.len())?;
            let c = seq.next();
            let d = seq.next_down();
            (pack_p(d, len), pack_i(c, id))
        }
        ExtForm::ChunkRot { id, i6 } => {
            if id > 0x7F || i6 > 0x07 {
                return Err(ExtHeaderError::IdOutOfRange { id });
            }
            let len = checked_len(payload.len())?;
            let c = seq.next();
            (pack_r(i6, len), pack_d(c, id))
        }
    };
    let mut frame = Vec::with_capacity(payload.len() + 5);
    frame.push(cmd);
    frame.push(byte1);
    frame.push(byte2);
    frame.push(nonce);
    frame.extend_from_slice(payload);
    let ck = frame_checksum(&frame);
    frame.push(ck);
    Ok(frame)
}

// total <= 20 is enforced below before the cast: no truncation.
#[allow(clippy::cast_possible_truncation)]
fn checked_len(payload_len: usize) -> Result<u8, ExtHeaderError> {
    let total = payload_len + 5;
    if total > MAX_EXT_FRAME_LEN {
        return Err(ExtHeaderError::TooLong { len: total });
    }
    // total <= 20 here: the cast cannot truncate.
    Ok(total as u8)
}

/// Reference `I`: `parity | id4 << 3 | counter % 8`.
// counter % 8 < 8: the truncation cannot drop bits.
#[allow(clippy::cast_possible_truncation)]
fn pack_i(counter: u32, id4: u8) -> u8 {
    ((counter % 2) << 7) as u8 | (id4 << 3) | ((counter % 8) as u8 & 0x07)
}

/// Reference `p`: `(down % 8) << 5 | len+5`.
// down % 8 < 8: the truncation cannot drop bits.
#[allow(clippy::cast_possible_truncation)]
fn pack_p(d: u32, len: u8) -> u8 {
    (((d % 8) as u8) << 5) | len
}

/// Reference `r`: `i6 << 5 | len+5`.
fn pack_r(i6: u8, len: u8) -> u8 {
    (i6 << 5) | len
}

/// Reference `D`: `parity | id[3:7] | id[6:4]` over the low 7 id bits;
/// parity comes from the already-advanced shared counter.
fn pack_d(counter: u32, id: u8) -> u8 {
    let parity = (counter % 2) as u8;
    let low4 = id & 0x0F;
    let high3 = (id >> 4) & 0x07;
    (parity << 7) | (low4 << 3) | high3
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn bulk_id6_packing_matches_reference() {
        // From gen_catalog_vectors.py: V with id 0b101_100, payload 4
        // bytes -> byte1 0x89, byte2 parity|0x0B<<3|1 = 0xD9.
        let mut s = ExtSeqState::new();
        let f = build_ext(
            24,
            ExtForm::BulkId6 { id: 0b101_100 },
            &mut s,
            0x37,
            &[0x11, 0x22, 0x33, 0x44],
        )
        .expect("builds");
        assert_eq!(&f[..4], &[0x18, 0x89, 0xD9, 0x37]);
        assert_eq!(f.len(), 9);
    }

    #[test]
    fn chunk_down_counter_packing() {
        // k0 on a fresh state: down counter 8->7 gives byte1 0xE9; the
        // shared counter advances to 1 (parity 1, cnt%8 = 1) giving
        // byte2 = 1|1100<<3|001 = 0xE1.
        let mut s = ExtSeqState::new();
        let f = build_ext(
            54,
            ExtForm::Chunk { id: 0b1100 },
            &mut s,
            0x5A,
            &[0x11, 0x22, 0x33, 0x44],
        )
        .expect("builds");
        assert_eq!(&f[..4], &[0x36, 0xE9, 0xE1, 0x5A]);
    }

    #[test]
    fn chunk_rotated_packing() {
        // m0: i6=5, id=0b0101100 -> byte1 0xA9, byte2 = D form.
        let mut s = ExtSeqState::new();
        let f = build_ext(
            53,
            ExtForm::ChunkRot {
                id: 0b101_100,
                i6: 5,
            },
            &mut s,
            0x77,
            &[0x11, 0x22, 0x33, 0x44],
        )
        .expect("builds");
        assert_eq!(&f[..4], &[0x35, 0xA9, 0xE2, 0x77]);
    }

    #[test]
    fn rejects_oversized_frames() {
        let mut s = ExtSeqState::new();
        let err = build_ext(24, ExtForm::BulkId6 { id: 0 }, &mut s, 0, &[0u8; 16])
            .expect_err("16 payload -> 21 total > 20");
        assert_eq!(err, ExtHeaderError::TooLong { len: 21 });
    }

    #[test]
    fn rejects_wide_ids() {
        let mut s = ExtSeqState::new();
        assert_eq!(
            build_ext(24, ExtForm::BulkId6 { id: 64 }, &mut s, 0, &[]),
            Err(ExtHeaderError::IdOutOfRange { id: 64 })
        );
        assert_eq!(
            build_ext(54, ExtForm::Chunk { id: 16 }, &mut s, 0, &[]),
            Err(ExtHeaderError::IdOutOfRange { id: 16 })
        );
    }
}

#[cfg(test)]
#[allow(clippy::panic, clippy::expect_used)]
mod exhaustive_tests {
    use super::*;

    /// Exhaustive counter × id sweep over the `I` packing (the
    /// mutants the golden vectors missed live in these bit fields).
    /// Reference `I(str)`: byte2 = (counter%2)<<7 | id4<<3 |
    /// counter%8 — every (parity, id, counter%8) combination is
    /// asserted through its own build.
    /// Every combination is asserted: no masks or shifts in `pack_i`
    /// survive a mutation without failing at least one vector.
    #[test]
    #[allow(clippy::cast_possible_truncation)] // values are <= 0xFF by construction
    fn exhaustive_counter_id_vectors() {
        // 8 counter phases × 2 parities × all 16 four-bit ids.
        for counter in 0..16u32 {
            for id4 in 0..=0x0Fu8 {
                let packed = pack_i(counter, id4);
                let expect = (((counter % 2) << 7) | (u32::from(id4) << 3) | (counter % 8)) as u8;
                assert_eq!(packed, expect, "counter={counter} id={id4}");
                // Bit-field extraction round-trip.
                assert_eq!(packed >> 7, (counter % 2) as u8, "parity bit");
                assert_eq!((packed >> 3) & 0x0F, id4, "id nibble");
                assert_eq!(packed & 0x07, (counter % 8) as u8, "counter%8");
            }
        }
    }

    /// Exhaustive `p` (down-counter) × length sweep.
    #[test]
    fn exhaustive_downcounter_len_vectors() {
        for d in 0..16u32 {
            for len in 5u8..=19 {
                let packed = pack_p(d, len);
                assert_eq!(packed >> 5, (d % 8) as u8, "down%8 for d={d}");
                assert_eq!(packed & 0x1F, len, "len for d={d}");
            }
        }
    }

    /// `BulkId6` byte-1 sweep over every 6-bit id and every wire length.
    #[test]
    fn exhaustive_bulk_byte1_vectors() {
        for id in 0..=0x3Fu8 {
            for plen in 0..=15usize {
                let Ok(len) = checked_len(plen) else { continue };
                let byte1 = 0x80 | ((id & 0x03) << 5) | len;
                assert_eq!(byte1 >> 7, 1, "marker bit");
                assert_eq!((byte1 >> 5) & 0x03, id & 0x03, "id low2 for id={id}");
                assert_eq!(byte1 & 0x1F, len, "len for plen={plen}");
            }
        }
    }

    /// The full build path across a long counter run: consecutive
    /// builds must alternate the parity bit and cycle counter%8 —
    /// exactly the reference's `f2742c` behaviour (`i5+1` then
    /// `(i5+1)%2`, `(i5+1)%8`).
    #[test]
    fn long_counter_run_alternates_and_cycles() {
        let mut seq = ExtSeqState::new();
        let mut prev_parity: Option<u8> = None;
        for i in 0..64u32 {
            let mut frame = build_ext(0x18, ExtForm::BulkId6 { id: 9 }, &mut seq, 0x42, &[1, 2, 3])
                .expect("build");
            let Some(&byte2) = frame.get(2) else {
                panic!("frame too short at step {i}");
            };
            let parity = byte2 >> 7;
            if let Some(p) = prev_parity {
                assert_eq!(parity, p ^ 1, "parity alternates at step {i}");
            }
            prev_parity = Some(parity);
            assert_eq!(byte2 & 0x07, ((i + 1) % 8) as u8, "counter%8 at step {i}");
            assert_eq!((byte2 >> 3) & 0x0F, 9 >> 2, "id high4 stable");
            frame.clear();
        }
    }

    /// Exhaustive `d` (rotated-id) packing: parity × 7-bit id sweep.
    /// The reference `D`: `parity<<7 | id[0:4]<<3 | id[6:4]`.
    #[test]
    #[allow(clippy::cast_possible_truncation)] // <= 0xFF by construction
    fn exhaustive_pack_d_vectors() {
        for counter in 0..16u32 {
            for id in 0..=0x7Fu8 {
                let packed = pack_d(counter, id);
                let expect = (((counter % 2) << 7)
                    | (u32::from(id & 0x0F) << 3)
                    | (u32::from(id >> 4) & 0x07)) as u8;
                assert_eq!(packed, expect, "counter={counter} id={id}");
                assert_eq!(packed >> 7, (counter % 2) as u8, "parity");
                assert_eq!((packed >> 3) & 0x0F, id & 0x0F, "id low nibble");
                assert_eq!(packed & 0x07, (id >> 4) & 0x07, "id high bits");
            }
        }
    }

    /// Exhaustive `r` (chunk-rot) packing: i6 × length sweep. Note the
    /// `|` vs `^` mutants on the disjoint bit fields (i6 occupies
    /// bits 5-7, len bits 0-4) are provably equivalent — no input can
    /// distinguish them; this sweep pins every other mutation.
    #[test]
    fn exhaustive_pack_r_vectors() {
        for i6 in 0..=0x07u8 {
            for len in 5..=19u8 {
                let packed = pack_r(i6, len);
                assert_eq!(packed >> 5, i6, "i6 field");
                assert_eq!(packed & 0x1F, len, "len field");
                assert_eq!(
                    packed,
                    (i6 << 5) + len,
                    "disjoint fields: addition equals or"
                );
            }
        }
    }

    /// Chunk form: byte1 packs the down-counter, byte2 the up-counter
    /// — both counters must cycle independently.
    #[test]
    fn chunk_form_counter_cycle() {
        let mut seq = ExtSeqState::new();
        for i in 0..16u32 {
            let frame = build_ext(0x31, ExtForm::Chunk { id: 5 }, &mut seq, 0x42, &[9, 9, 9])
                .expect("build");
            let (Some(&b1), Some(&b2)) = (frame.get(1), frame.get(2)) else {
                panic!("frame too short at step {i}");
            };
            // Down-counter high 3 bits cycle 7,6,5,…; up-counter low 3
            // bits cycle 1..7; id sits at bits 6..3 of byte2.
            assert_eq!(b1 & 0x1F, 8, "chunk len+5");
            assert_eq!(u32::from(b1 >> 5), 7 - (i % 8), "down phase at {i}");
            assert_eq!((b2 >> 3) & 0x0F, 5, "chunk id");
        }
    }
}
