//! OTA packet construction — the `s1` DFU protocol (evidence
//! `s1/c.java`, `s1/d.java`, `s1/b.java`; EV-F-01..05).
//!
//! Wire commands (all little-endian, one-byte sequence number that
//! increments per command):
//!
//! | Command | Frame | Notes |
//! |---|---|---|
//! | enter bootloader | `CC AA 55 EE 12 19 E4` | fixed magic, no seq |
//! | start | `91 seq 01` | `c.h()` |
//! | init | `92 seq 01 00 03 00 04 00 05 00 06 00` | `c.f()` — the five 2-byte sub-commands |
//! | data | `20 seq <chunk>` | `c.j()` — chunk = MTU − 5 bytes |
//! | positioned data | `A0 seq offset:u32 remaining:u32 <chunk>` | `c.k()` — resume form |
//! | offset probe | `91 seq 02 offset:u16 <md5 prefix 4B or FF FF FF FF>` | `c.g()` |
//!
//! The image is transferred **as-is** (raw file bytes, no
//! client-side decryption or CRC — `d` is a pure chunker); the
//! payload is encrypted for the device bootloader. Integrity rides
//! on the OTA metadata's `mdf` field, which is the MD5 of the file
//! (verified against the live JSMG 1.02 download).

/// The OTA service UUID (evidence `s1/b.java` constant `C`).
pub const OTA_SERVICE_UUID: &str = "0000ff12-0000-1000-8000-00805f9b34fb";
/// The TX (write, no-response) characteristic UUID (evidence `b.D`
/// → `writeCharacteristic` on `f6645y`... the notify characteristic
/// is `ff14` and the write target `ff15`).
pub const OTA_TX_UUID: &str = "0000ff15-0000-1000-8000-00805f9b34fb";
/// The RX (notify) characteristic UUID (evidence `b.E`).
pub const OTA_RX_UUID: &str = "0000ff14-0000-1000-8000-00805f9b34fb";

/// The enter-bootloader magic (evidence `c.i()` constant
/// `{-52, -86, 85, -18, 18, 25, -28}`).
pub const OTA_MAGIC: [u8; 7] = [0xCC, 0xAA, 0x55, 0xEE, 0x12, 0x19, 0xE4];

/// The MTU the client requests (evidence `b.a.onDescriptorWrite`:
/// `requestMtu(517)`).
pub const DEFAULT_MTU: usize = 517;

/// ATT payload per write at [`DEFAULT_MTU`] (MTU − 3 ATT bytes).
pub const MAX_CHUNK: usize = DEFAULT_MTU - 3;

/// Errors from OTA packet construction.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OtaPacketError {
    /// Empty image.
    #[error("empty image")]
    EmptyImage,
    /// Offset past the image end.
    #[error("offset {offset} out of range (len {len})")]
    OffsetOutOfRange {
        /// Requested offset.
        offset: usize,
        /// Image length.
        len: usize,
    },
}

/// The start frame (`c.h()`): `91 seq 01`.
#[must_use]
pub fn start_frame(seq: u8) -> [u8; 3] {
    [0x91, seq, 0x01]
}

/// The init frame (`c.f()`): `92 seq` followed by the five two-byte
/// sub-commands `01 00 03 00 04 00 05 00 06 00` (the nested
/// `e()/d()/c()/a()/b()` builders).
#[must_use]
pub fn init_frame(seq: u8) -> [u8; 12] {
    [
        0x92, seq, 0x01, 0x00, 0x03, 0x00, 0x04, 0x00, 0x05, 0x00, 0x06, 0x00,
    ]
}

/// The plain data frame (`c.j()`): `20 seq <chunk>` where the chunk
/// is at most `chunk_len − 2` bytes (`d.a(position)`).
///
/// # Errors
/// Returns [`OtaPacketError::EmptyImage`] for empty images and
/// [`OtaPacketError::OffsetOutOfRange`] for offsets past the end.
pub fn data_frame(
    seq: u8,
    image: &[u8],
    offset: usize,
    chunk_len: usize,
) -> Result<Vec<u8>, OtaPacketError> {
    if image.is_empty() {
        return Err(OtaPacketError::EmptyImage);
    }
    let payload_max = chunk_len.saturating_sub(2);
    if offset >= image.len() {
        return Err(OtaPacketError::OffsetOutOfRange {
            offset,
            len: image.len(),
        });
    }
    let end = (offset + payload_max).min(image.len());
    let mut out = Vec::with_capacity(2 + (end - offset));
    out.push(0x20);
    out.push(seq);
    out.extend_from_slice(
        image
            .get(offset..end)
            .ok_or(OtaPacketError::OffsetOutOfRange {
                offset,
                len: image.len(),
            })?,
    );
    Ok(out)
}

/// The positioned data frame (`c.k()`): `A0 seq offset:u32
/// remaining:u32 <chunk>` — the resume form after a reconnect, where
/// `offset` is `d.e()` (current position) and `remaining` is
/// `d.g()` (bytes left in the window).
///
/// # Errors
/// As [`data_frame`].
pub fn positioned_frame(
    seq: u8,
    image: &[u8],
    offset: usize,
    window_remaining: usize,
    chunk_len: usize,
) -> Result<Vec<u8>, OtaPacketError> {
    if image.is_empty() {
        return Err(OtaPacketError::EmptyImage);
    }
    if offset >= image.len() {
        return Err(OtaPacketError::OffsetOutOfRange {
            offset,
            len: image.len(),
        });
    }
    let payload_max = chunk_len.saturating_sub(10);
    let end = (offset + payload_max).min(image.len());
    let mut out = Vec::with_capacity(10 + (end - offset));
    out.push(0xA0);
    out.push(seq);
    let off32 = u32::try_from(offset).unwrap_or(u32::MAX);
    let rem32 = u32::try_from(window_remaining).unwrap_or(u32::MAX);
    out.extend_from_slice(&off32.to_le_bytes());
    out.extend_from_slice(&rem32.to_le_bytes());
    out.extend_from_slice(
        image
            .get(offset..end)
            .ok_or(OtaPacketError::OffsetOutOfRange {
                offset,
                len: image.len(),
            })?,
    );
    Ok(out)
}

/// The offset probe (`c.g()`): `91 seq 02 offset:u16 <md5 prefix or
/// FF FF FF FF>` — asks the device to confirm/resume at `offset`
/// with the image's MD5 first four bytes (or the wildcard).
#[must_use]
pub fn offset_frame(seq: u8, offset: u16, md5_prefix: Option<[u8; 4]>) -> [u8; 9] {
    let mut out = [0u8; 9];
    out[0] = 0x91;
    out[1] = seq;
    out[2] = 0x02;
    out[3] = (offset & 0xFF) as u8;
    out[4] = ((offset >> 8) & 0xFF) as u8;
    match md5_prefix {
        Some(p) => out[5..9].copy_from_slice(&p),
        None => out[5..9].copy_from_slice(&[0xFF; 4]),
    }
    out
}

/// The next sequence number (wraps at 256 like the reference's
/// `byte` counter).
#[must_use]
pub const fn next_seq(seq: u8) -> u8 {
    seq.wrapping_add(1)
}

#[cfg(test)]
#[allow(clippy::panic, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn magic_matches_the_reference_constant() {
        // s1/c.java: {-52, -86, 85, -18, 18, 25, -28}
        assert_eq!(OTA_MAGIC, [0xCC, 0xAA, 0x55, 0xEE, 0x12, 0x19, 0xE4]);
    }

    #[test]
    fn uuids_match_the_reference() {
        assert_eq!(OTA_SERVICE_UUID, "0000ff12-0000-1000-8000-00805f9b34fb");
        assert_eq!(OTA_TX_UUID, "0000ff15-0000-1000-8000-00805f9b34fb");
        assert_eq!(OTA_RX_UUID, "0000ff14-0000-1000-8000-00805f9b34fb");
    }

    #[test]
    fn start_and_init_frames_match_the_builders() {
        assert_eq!(start_frame(3), [0x91, 3, 0x01]);
        assert_eq!(
            init_frame(0),
            [
                0x92, 0, 0x01, 0x00, 0x03, 0x00, 0x04, 0x00, 0x05, 0x00, 0x06, 0x00
            ]
        );
    }

    #[test]
    fn data_frame_carries_chunk_minus_header() {
        let image = vec![0xABu8; 40];
        // chunk_len 20 -> 18 payload bytes.
        let f = data_frame(7, &image, 0, 20).expect("frame");
        assert_eq!(f[..2], [0x20, 7]);
        assert_eq!(f.len(), 20);
        assert!(f[2..].iter().all(|&b| b == 0xAB));
        // offset continuation
        let f2 = data_frame(8, &image, 36, 20).expect("frame");
        assert_eq!(f2.len(), 2 + 4, "last partial chunk");
    }

    #[test]
    fn data_frame_rejects_bad_input() {
        assert!(matches!(
            data_frame(0, &[], 0, 20),
            Err(OtaPacketError::EmptyImage)
        ));
        let image = vec![1u8; 10];
        assert!(matches!(
            data_frame(0, &image, 10, 20),
            Err(OtaPacketError::OffsetOutOfRange {
                offset: 10,
                len: 10
            })
        ));
    }

    #[test]
    fn positioned_frame_carries_offset_and_remaining() {
        let image = vec![7u8; 600];
        let f = positioned_frame(1, &image, 40, 560, MAX_CHUNK).expect("frame");
        assert_eq!(f[0], 0xA0);
        assert_eq!(f[1], 1);
        assert_eq!(&f[2..6], &40u32.to_le_bytes());
        assert_eq!(&f[6..10], &560u32.to_le_bytes());
        // payload max = chunk 514 − 10 header = 504, capped by the
        // 560 remaining bytes.
        assert_eq!(f.len(), 10 + 504);
    }

    #[test]
    fn offset_frame_forms() {
        let f = offset_frame(2, 300, Some([0x11, 0x22, 0x33, 0x44]));
        assert_eq!(f, [0x91, 2, 0x02, 0x2C, 0x01, 0x11, 0x22, 0x33, 0x44]);
        let wildcard = offset_frame(3, 0, None);
        assert_eq!(&wildcard[5..9], &[0xFF; 4]);
    }

    #[test]
    fn seq_wraps_like_a_byte() {
        assert_eq!(next_seq(0), 1);
        assert_eq!(next_seq(255), 0);
    }

    #[test]
    fn chunk_math_matches_the_mtu_evidence() {
        // requestMtu(517) -> ATT payload 514 (b.m0: mtu-3), data
        // frame payload 514-2 = 512... the reference feeds the whole
        // ATT payload into the frame builder: [0x20, seq] + 512.
        assert_eq!(MAX_CHUNK, 514);
        let image = vec![9u8; 600];
        let f = data_frame(0, &image, 0, MAX_CHUNK).expect("frame");
        assert_eq!(f.len(), 514);
        assert_eq!(f[2..].len(), 512);
    }
}
