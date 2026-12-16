//! Wire obfuscation codec (Spec: PROTO-0003).
//!
//! Plain frames never hit the GATT characteristic directly; both
//! directions pass through this byte-shuffle + XOR-pad codec. Tables are
//! ground-truth extracts (EV-D-01); decompiler symbolization of the
//! original constants was NOT trusted (see evidence/01-recon-report.md).

use thiserror::Error;

use crate::tables::{FRAME_PAD, PAYLOAD_PAD};

/// Plain-form frames are limited to 20 bytes: the 15-entry payload pad
/// covers arithmetic on frame byte indices 4..=18 (`PAYLOAD_PAD[i-4]`,
/// `i-4 <= 14`), i.e. payload bytes plus everything up to but excluding
/// the checksum of a 20-byte frame; the 40-byte frame pad (two 20-byte
/// halves) covers the final XOR pass of exactly that span. Device→app
/// button-data frames (cmd 0x1F) are exactly 20 bytes, which fixes the
/// bound. Longer data must use the extended header forms
/// (Spec: PROTO-0003).
pub const MAX_PLAIN_FRAME_LEN: usize = 20;

/// Errors from the wire codec.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum WireDecodeError {
    /// Buffer is shorter than a minimal frame.
    #[error("wire frame too short: {len} bytes, minimum 5")]
    TooShort {
        /// Actual length.
        len: usize,
    },
    /// Plain-form frames above 20 bytes exceed the pad tables
    /// (Spec: PROTO-0003).
    #[error("frame length {len} exceeds plain-form maximum {MAX_PLAIN_FRAME_LEN}")]
    PlainFrameTooLong {
        /// Actual length.
        len: usize,
    },
    /// The frame is longer than the frame pad can cover.
    #[error("frame length {len} exceeds frame pad coverage {max}")]
    PadOverflow {
        /// Actual length.
        len: usize,
        /// Maximum supported length (20).
        max: usize,
    },
}

#[inline]
fn mix(seq: u8, rand: u8) -> u8 {
    seq.wrapping_add(rand)
}

/// Encode a plain frame to its wire form (app→device).
///
/// Spec: PROTO-0003 "Encode". Input length must be 5..=16.
///
/// # Errors
/// Returns [`WireDecodeError`] when the input length is outside 5..=16.
// Indexing below is bounds-proven: `n` is checked to be 5..=16 on entry,
// table indices are u8-widened into 256-entry (resp. 15/40-entry, with
// n-5 <= 11 < 15 and n <= 16 < 20) tables. The parser lint is therefore
// silenced for this hot path with the invariant documented here.
#[allow(clippy::indexing_slicing)]
pub fn encode_wire(plain: &[u8]) -> Result<Vec<u8>, WireDecodeError> {
    let n = plain.len();
    if n < 5 {
        return Err(WireDecodeError::TooShort { len: n });
    }
    if n > MAX_PLAIN_FRAME_LEN {
        return Err(WireDecodeError::PlainFrameTooLong { len: n });
    }
    let cmd = plain[0];
    let len_b = plain[1];
    let seq = plain[2];
    let rand = plain[3];

    let mut out = vec![0u8; n];
    out[0] = cmd ^ mix(seq, rand).wrapping_sub(154);
    out[1] = len_b ^ mix(seq, rand).wrapping_add(155);
    out[2] = seq.wrapping_sub(173) ^ rand;
    out[3] = rand.wrapping_add(191) ^ 0xDB;
    for (i, out_i) in out.iter_mut().enumerate().take(n - 1).skip(4) {
        *out_i = plain[i] ^ mix(seq, rand).wrapping_sub(PAYLOAD_PAD[i - 4]);
    }
    out[n - 1] = plain[n - 1];
    let half = if out[3] & 0x02 != 0 { 0x14 } else { 0x00 };
    for (i, out_i) in out.iter_mut().enumerate() {
        *out_i ^= FRAME_PAD[half + i];
    }
    Ok(out)
}

/// Decode a wire frame to its plain form (device→app).
///
/// Spec: PROTO-0003 "Decode". Input length must be 5..=16.
///
/// # Errors
/// Returns [`WireDecodeError`] when the input length is outside 5..=16.
// Same bounds proof as `encode_wire`: n in 5..=16 keeps every pad index
// inside its table.
#[allow(clippy::indexing_slicing)]
pub fn decode_wire(wire: &[u8]) -> Result<Vec<u8>, WireDecodeError> {
    let n = wire.len();
    if n < 5 {
        return Err(WireDecodeError::TooShort { len: n });
    }
    if n > MAX_PLAIN_FRAME_LEN {
        return Err(WireDecodeError::PlainFrameTooLong { len: n });
    }
    let half = if (wire[3] ^ FRAME_PAD[3]) & 0x02 != 0 {
        0x14
    } else {
        0x00
    };

    let mut plain = vec![0u8; n];
    for (i, p) in plain.iter_mut().enumerate() {
        *p = wire[i] ^ FRAME_PAD[half + i];
    }
    let rand = plain[3] ^ 0xDB;
    let rand = rand.wrapping_sub(191);
    plain[3] = rand;
    let seq = plain[2] ^ rand;
    let seq = seq.wrapping_add(173);
    plain[2] = seq;
    plain[1] ^= seq.wrapping_add(rand).wrapping_add(155);
    plain[0] ^= seq.wrapping_add(rand).wrapping_sub(154);
    // The arithmetic layer covers bytes 4..=n-2; the checksum byte
    // (n-1) is copied unchanged by the encoder, so the decoder must not
    // apply the payload pad to it (Spec: PROTO-0003; the reference
    // loops stop before the last byte).
    for i in 4..n - 1 {
        // MAX_PLAIN_FRAME_LEN == 16 keeps i-4 within 0..=11 < 15.
        plain[i] ^= seq.wrapping_add(rand).wrapping_sub(PAYLOAD_PAD[i - 4]);
    }
    Ok(plain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Frame;

    #[test]
    fn round_trip_empty_payload() {
        let plain = [0x91u8, 0x05, 0x01, 0x37, 0x00];
        let wire = encode_wire(&plain).expect("encode");
        assert_eq!(decode_wire(&wire).expect("decode"), plain.to_vec());
    }

    #[test]
    fn rejects_oversized_plain_form() {
        let plain = [0u8; MAX_PLAIN_FRAME_LEN + 1];
        assert!(matches!(
            encode_wire(&plain),
            Err(WireDecodeError::PlainFrameTooLong { len: 21 })
        ));
    }

    #[test]
    fn pad_half_is_self_synchronizing() {
        // Both pad halves must decode correctly: force each half by
        // picking rand values that differ in bit 1 after encoding.
        for rand in [0x00u8, 0x01, 0x10, 0xff] {
            let plain = [0x16u8, 0x08, 0x03, rand, 0x03, 0xdf, 0xa9, 0x02];
            let wire = encode_wire(&plain).expect("encode");
            assert_eq!(decode_wire(&wire).expect("decode"), plain.to_vec());
        }
    }

    #[test]
    fn twenty_byte_button_frames_round_trip() {
        // Device→app button-data frames (cmd 0x1F) are exactly 20 bytes
        // (Spec: PROTO-0004); they must survive the codec in both
        // directions.
        let frame = Frame::new(
            0x1F,
            0x01,
            0x37,
            &[0x5C, 0, 0, 0, 1, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0],
        );
        let plain = frame.to_bytes();
        assert_eq!(plain.len(), 20);
        let wire = encode_wire(&plain).expect("20-byte frame encodes");
        assert_eq!(decode_wire(&wire).expect("decodes"), plain);
    }

    #[test]
    fn rejects_short_input() {
        assert!(matches!(
            decode_wire(&[1, 2, 3, 4]),
            Err(WireDecodeError::TooShort { len: 4 })
        ));
    }
}
