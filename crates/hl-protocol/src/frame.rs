//! Frame construction and parsing (Spec: PROTO-0002).

use thiserror::Error;

use crate::checksum::verify_frame_checksum;

/// Maximum frame length the protocol addresses with an 8-bit length byte
/// (`u8::MAX`). The wire codec additionally limits *plain-form* frames.
pub const MAX_FRAME_LEN: usize = 255;

/// Errors returned when parsing a frame from bytes.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FrameError {
    /// Fewer than 5 bytes (header + checksum).
    #[error("frame too short: {len} bytes, minimum 5")]
    TooShort {
        /// Actual length.
        len: usize,
    },
    /// The length byte does not match the actual buffer length.
    #[error("length byte {len_byte} != actual length {actual}")]
    LengthMismatch {
        /// Declared length byte (frame[1]).
        len_byte: u8,
        /// Actual buffer length.
        actual: usize,
    },
    /// Trailing checksum byte does not match the computed checksum.
    #[error("checksum mismatch: expected {expected:02x}, got {got:02x}")]
    BadChecksum {
        /// Computed checksum.
        expected: u8,
        /// Received checksum byte.
        got: u8,
    },
}

/// A plain (pre-wire-codec) protocol frame.
///
/// Layout: `[cmd][len][seq][rand][payload…][ck]` — Spec: PROTO-0002.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Command ID (frame byte 0). See `command`.
    pub cmd: u8,
    /// Sequence byte (frame byte 2) — correlates responses to requests.
    pub seq: u8,
    /// Per-frame random nonce (frame byte 3).
    pub rand: u8,
    /// Command-specific payload (frame bytes 4..n-1).
    pub payload: Vec<u8>,
}

impl Frame {
    /// Build a frame with an explicit `seq` and `rand`, appending the
    /// checksum. `seq` is normally produced by [`crate::SeqState`].
    #[must_use]
    pub fn new(cmd: u8, seq: u8, rand: u8, payload: &[u8]) -> Self {
        let mut bytes = Vec::with_capacity(payload.len() + 5);
        bytes.push(cmd);
        bytes.push(u8::try_from(payload.len() + 5).unwrap_or(u8::MAX));
        bytes.push(seq);
        bytes.push(rand);
        bytes.extend_from_slice(payload);
        let ck = crate::checksum::frame_checksum(&bytes);
        bytes.push(ck);
        Self {
            cmd,
            seq,
            rand,
            payload: payload.to_vec(),
        }
    }

    /// Serialize to bytes (the plain form; apply `wire::encode_wire`
    /// before writing to GATT).
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.payload.len() + 5);
        bytes.push(self.cmd);
        bytes.push(self.len_byte());
        bytes.push(self.seq);
        bytes.push(self.rand);
        bytes.extend_from_slice(&self.payload);
        let ck = crate::checksum::frame_checksum(&bytes);
        bytes.push(ck);
        bytes
    }

    /// The length byte: total frame length (`payload + 5`).
    #[must_use]
    pub fn len_byte(&self) -> u8 {
        u8::try_from(self.payload.len() + 5).unwrap_or(u8::MAX)
    }

    /// Frame length in bytes including header and checksum.
    #[must_use]
    pub fn wire_len(&self) -> usize {
        self.payload.len() + 5
    }

    /// Rewrite the sequence byte of an already-serialized frame and
    /// refresh the trailing checksum.
    ///
    /// Returns `None` (untouched buffer) when `bytes` is shorter than a
    /// minimal 5-byte frame.
    #[allow(clippy::indexing_slicing)]
    #[must_use]
    pub fn reseq(bytes: &mut [u8], seq: u8) -> Option<()> {
        if bytes.len() < 5 {
            return None;
        }
        bytes[2] = seq;
        let last = bytes.len() - 1;
        bytes[last] = crate::checksum::frame_checksum(&bytes[..last]);
        Some(())
    }

    /// Parse and validate a plain-form frame buffer.
    ///
    /// Verifies minimum length, the length byte and the checksum
    /// (Spec: PROTO-0002 error cases).
    ///
    /// # Errors
    /// Returns [`FrameError`] variants for short frames, length-byte
    /// mismatches and checksum failures.
    // Indexing below is bounds-proven: `n >= 5` is checked on entry, so
    // byte accesses 0..=4 and the `n-1` split are always in range.
    #[allow(clippy::indexing_slicing)]
    pub fn parse(bytes: &[u8]) -> Result<Self, FrameError> {
        let n = bytes.len();
        if n < 5 {
            return Err(FrameError::TooShort { len: n });
        }
        let len_byte = bytes[1];
        if usize::from(len_byte) != n {
            return Err(FrameError::LengthMismatch {
                len_byte,
                actual: n,
            });
        }
        if !verify_frame_checksum(bytes) {
            let (rest, got) = bytes.split_at(n - 1);
            return Err(FrameError::BadChecksum {
                expected: crate::checksum::frame_checksum(rest),
                got: got[0],
            });
        }
        Ok(Self {
            cmd: bytes[0],
            seq: bytes[2],
            rand: bytes[3],
            payload: bytes[4..n - 1].to_vec(),
        })
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let f = Frame::new(0x91, 0x01, 0x37, &[]);
        let bytes = f.to_bytes();
        assert_eq!(bytes.len(), 5);
        let back = Frame::parse(&bytes).expect("parse");
        assert_eq!(back, f);
    }

    #[test]
    fn length_byte_is_payload_plus_five() {
        let f = Frame::new(0x16, 0x03, 0x9c, &[0x03, 0xdf, 0xa9, 0x01]);
        assert_eq!(f.len_byte(), 9);
    }

    #[test]
    fn rejects_short() {
        assert_eq!(
            Frame::parse(&[1, 2, 3]),
            Err(FrameError::TooShort { len: 3 })
        );
    }

    #[test]
    fn rejects_length_mismatch() {
        let f = Frame::new(0x91, 1, 2, &[]);
        let mut bytes = f.to_bytes();
        bytes[1] = 9;
        assert!(matches!(
            Frame::parse(&bytes),
            Err(FrameError::LengthMismatch { .. })
        ));
    }

    #[test]
    fn rejects_bad_checksum() {
        let f = Frame::new(0x91, 1, 2, &[]);
        let mut bytes = f.to_bytes();
        let last = bytes.len() - 1;
        bytes[last] = bytes[last].wrapping_add(1);
        assert!(matches!(
            Frame::parse(&bytes),
            Err(FrameError::BadChecksum { .. })
        ));
    }

    #[test]
    fn clamps_oversized_payload_length() {
        // A payload of 251+ bytes cannot be represented; the constructor
        // clamps the length byte and parse() then rejects the mismatch,
        // which callers must treat as a programming error surfaced in
        // debug via the builders' payload limits (commands never exceed
        // the protocol's 31-byte payload budgets).
        let f = Frame::new(0x91, 1, 2, &[0u8; 300]);
        assert_eq!(f.len_byte(), u8::MAX);
    }
}
