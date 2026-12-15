//! OTA packet construction (Spec: PROTO-0006).
//!
//! Layout: `[chunk_index LE16][≤16-byte chunk, 0xFF-padded to the 18-byte
//! span][CRC-16 LE16]` — the CRC covers the fixed 18-byte header+data
//! region including padding. Control frames (`00 FF`, `01 FF`, END) are
//! also defined here. Evidence: EV-E-01..03.

use thiserror::Error;

/// Fixed on-wire length of every OTA data packet.
pub const OTA_PACKET_LEN: usize = 20;

/// Image chunk size carried per packet.
pub const CHUNK_LEN: usize = 16;

/// Read-back verification cadence: after every 128 bytes written.
pub const VERIFY_EVERY: usize = 128;

/// Errors from OTA packet construction.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum OtaPacketError {
    /// Chunk index does not exist in the image.
    #[error("chunk index {index} out of range (total {total})")]
    IndexOutOfRange {
        /// Requested chunk index.
        index: usize,
        /// Total chunk count.
        total: usize,
    },
    /// Empty image.
    #[error("empty image")]
    EmptyImage,
}

/// Total chunk count for an image of `len` bytes.
#[must_use]
pub fn chunk_count(len: usize) -> usize {
    if len == 0 { 0 } else { len.div_ceil(CHUNK_LEN) }
}

/// CRC-16 as used by the OTA layer: reflected, poly 0x8005 (0xA001
/// reflected), init 0xFFFF, no final xor — i.e. CRC-16/MODBUS parameters
/// (Spec: PROTO-0006; evidence EV-E-01: constants `-24575 & 0xFFFF =
/// 0xA001`, init `0xFFFF`).
#[must_use]
pub fn ota_crc16(bytes: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &b in bytes {
        crc ^= u16::from(b);
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xA001;
            } else {
                crc >>= 1;
            }
        }
    }
    crc
}

/// Build the data packet for chunk `index` of `image`.
///
/// The 18-byte span is padded with `0xFF` beyond the image end; the CRC
/// covers the padded span (evidence EV-E-01: the reference CRC loop runs
/// over the full `packet.len() - 2` region).
///
/// # Errors
/// Returns [`OtaPacketError::EmptyImage`] for empty images and
/// [`OtaPacketError::IndexOutOfRange`] when `index` is past the last
/// chunk.
// Indexing below is bounds-proven: `index < total` is checked on entry,
// `start < image.len() <= start + CHUNK_LEN`, and the packet array is a
// fixed [u8; 20] addressed with constants.
#[allow(clippy::indexing_slicing)]
pub fn ota_packet(image: &[u8], index: usize) -> Result<[u8; OTA_PACKET_LEN], OtaPacketError> {
    let total = chunk_count(image.len());
    if image.is_empty() {
        return Err(OtaPacketError::EmptyImage);
    }
    if index >= total {
        return Err(OtaPacketError::IndexOutOfRange { index, total });
    }
    let mut pkt = [0xFF_u8; OTA_PACKET_LEN];
    pkt[0] = u8::try_from(index & 0xFF).unwrap_or(0);
    pkt[1] = u8::try_from((index >> 8) & 0xFF).unwrap_or(0);
    let start = index * CHUNK_LEN;
    let end = (start + CHUNK_LEN).min(image.len());
    let n = end - start;
    pkt[2..2 + n].copy_from_slice(&image[start..end]);
    let crc = ota_crc16(&pkt[..OTA_PACKET_LEN - 2]);
    let last = OTA_PACKET_LEN - 2;
    pkt[last] = (crc & 0xFF) as u8;
    pkt[last + 1] = ((crc >> 8) & 0xFF) as u8;
    Ok(pkt)
}

/// Build the END control frame for a finished transfer.
///
/// `last_index` is the index of the final chunk (total − 1) — Spec:
/// PROTO-0006 open question 3 marks the semantics *Unverified* until
/// hardware test H-3; the frame carries it alongside its bitwise
/// complement, then two zero bytes and the CRC-16 over the first six
/// bytes (evidence EV-E-01).
#[must_use]
pub fn ota_end_frame(last_index: u16) -> [u8; 8] {
    let mut frame = [0u8; 8];
    frame[0] = 0x02;
    frame[1] = 0xFF;
    frame[2] = (last_index & 0xFF) as u8;
    frame[3] = ((last_index >> 8) & 0xFF) as u8;
    let complement = !last_index;
    frame[4] = (complement & 0xFF) as u8;
    frame[5] = ((complement >> 8) & 0xFF) as u8;
    // frame[6..8] stay zero per spec.
    let crc = ota_crc16(&frame[..6]);
    frame[6] = (crc & 0xFF) as u8;
    frame[7] = ((crc >> 8) & 0xFF) as u8;
    frame
}

/// OTA "prepare" control frame (`00 FF`).
#[must_use]
pub fn ota_prepare_frame() -> [u8; 2] {
    [0x00, 0xFF]
}

/// OTA "start" control frame (`01 FF`).
#[must_use]
pub fn ota_start_frame() -> [u8; 2] {
    [0x01, 0xFF]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_count_matches_ceil() {
        assert_eq!(chunk_count(0), 0);
        assert_eq!(chunk_count(1), 1);
        assert_eq!(chunk_count(16), 1);
        assert_eq!(chunk_count(17), 2);
        assert_eq!(chunk_count(1024), 64);
    }

    #[test]
    fn packet_carries_index_le() {
        let image = vec![7u8; 40];
        let pkt = ota_packet(&image, 2).expect("chunk 2 exists");
        assert_eq!(pkt[0], 2);
        assert_eq!(pkt[1], 0);
        assert_eq!(&pkt[2..6], &[7, 7, 7, 7]);
    }

    #[test]
    fn last_chunk_is_padded_and_crc_covers_padding() {
        let image = vec![9u8; 20];
        let pkt = ota_packet(&image, 1).expect("chunk 1 exists");
        // bytes 2..6 = 4 data bytes, 6..18 = 0xFF padding
        assert_eq!(&pkt[2..6], &[9, 9, 9, 9]);
        assert!(pkt[6..18].iter().all(|&b| b == 0xFF));
        // Recompute CRC over the 18-byte span including padding.
        let mut expect = [0xFF_u8; 20];
        expect[0] = 1;
        expect[1] = 0;
        expect[2..6].copy_from_slice(&[9, 9, 9, 9]);
        let crc = ota_crc16(&expect[..18]);
        assert_eq!(pkt[18], (crc & 0xFF) as u8);
        assert_eq!(pkt[19], ((crc >> 8) & 0xFF) as u8);
    }

    #[test]
    fn index_out_of_range_rejected() {
        let image = vec![1u8; 32];
        assert!(matches!(
            ota_packet(&image, 2),
            Err(OtaPacketError::IndexOutOfRange { index: 2, total: 2 })
        ));
        assert!(matches!(
            ota_packet(&[], 0),
            Err(OtaPacketError::EmptyImage)
        ));
    }

    #[test]
    fn end_frame_carries_complement() {
        let f = ota_end_frame(63);
        assert_eq!(&f[..2], &[0x02, 0xFF]);
        assert_eq!(&f[2..4], &[63, 0]);
        assert_eq!(&f[4..6], &[!63u8, 0xFF]);
        let crc = ota_crc16(&f[..6]);
        assert_eq!(&f[6..8], &[(crc & 0xFF) as u8, ((crc >> 8) & 0xFF) as u8]);
    }

    #[test]
    fn crc16_matches_modbus_reference() {
        // CRC-16/MODBUS("123456789") == 0x4B37 (standard check value).
        assert_eq!(ota_crc16(b"123456789"), 0x4B37);
    }
}
