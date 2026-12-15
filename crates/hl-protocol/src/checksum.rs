//! Frame checksum (Spec: PROTO-0002).
//!
//! `state = CHECKSUM_TABLE[state ^ byte]`, init 0, over all frame bytes
//! except the trailing checksum byte itself.

use crate::tables::CHECKSUM_TABLE;

/// Compute the substitution-table checksum of `bytes`.
///
/// Spec: PROTO-0002. Evidence: EV-D-01, EV-D-02 (bytecode-verified update
/// function; table extracted from the DEX payload).
// The table index below is a u8 widened to usize into a 256-entry
// array — it is always in bounds by construction.
#[allow(clippy::indexing_slicing)]
#[must_use]
pub fn frame_checksum(bytes: &[u8]) -> u8 {
    let mut state: u8 = 0;
    for &b in bytes {
        // CHECKSUM_TABLE has 256 entries; the u8 index widens to usize.
        state = CHECKSUM_TABLE[usize::from(state ^ b)];
    }
    state
}

/// Verify a full frame (payload + trailing checksum byte).
///
/// Returns `true` iff the last byte equals the checksum of the rest.
/// The reference app drops mismatched frames silently (EV-C-02).
#[must_use]
pub fn verify_frame_checksum(frame: &[u8]) -> bool {
    match frame.split_last() {
        Some((&ck, rest)) => frame_checksum(rest) == ck,
        None => false,
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_is_identity() {
        assert_eq!(frame_checksum(&[]), 0);
    }

    #[test]
    fn table_is_permutation() {
        let mut seen = [false; 256];
        for &v in &CHECKSUM_TABLE {
            let idx = usize::from(v);
            assert!(!seen[idx], "duplicate table entry 0x{v:02x}");
            seen[idx] = true;
        }
    }

    #[test]
    fn checksum_is_not_crc8_smbus() {
        // Sanity: the table is a custom permutation, not a named CRC-8
        // (checked exhaustively at analysis time; EV-D-01).
        // CRC-8/SMBUS (poly 0x07) of [0x00] would be 0x07; ours differs.
        assert_ne!(frame_checksum(&[0x00]), 0x07);
    }
}
