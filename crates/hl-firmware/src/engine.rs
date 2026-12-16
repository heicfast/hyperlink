//! OTA transfer engine — the `s1.u` port (evidence `s1/u.java`,
//! `s1/b.java`, `s1/c.java`, `s1/d.java`; EV-F-01..05).
//!
//! A typed client-side driver that decides *what to send next*. The
//! actual link I/O (GATT writes to [`crate::packet::OTA_TX_UUID`],
//! notifications on [`crate::packet::OTA_RX_UUID`]) is driven by the
//! caller, which keeps this pure and fault-injection-testable
//! without hardware.
//!
//! Transfer lifecycle (the `OtaUpdateActivity.f1`/`g1` flow over
//! `s1.b`):
//! 1. connect + discover the `ff12` service, subscribe to `ff14`,
//!    request MTU 517;
//! 2. write the [`crate::packet::OTA_MAGIC`] to enter the
//!    bootloader;
//! 3. [`start_frame`](crate::packet::start_frame) then
//!    [`init_frame`](crate::packet::init_frame);
//! 4. sequential [`packet::data_frame`] chunks (each write
//!    acknowledged by the link layer's write callback,
//!    `onCharacteristicWrite` → `X()`);
//! 5. after a reconnect: [`packet::offset_frame`] probe then
//!    [`packet::positioned_frame`] chunks;
//! 6. completion when the image is fully drained (`d.h()`).
//!
//! The image integrity is the OTA metadata's `mdf` MD5 (verified
//! against the live service); there is no per-packet CRC — the
//! bootloader owns the encrypted payload.

use crate::packet::{self, OtaPacketError};
use thiserror::Error;

/// Why a transfer failed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FailureKind {
    /// The image is empty.
    #[error("empty image")]
    EmptyImage,
    /// The negotiated MTU is too small to carry data.
    #[error("mtu {mtu} too small (need at least {min}")]
    MtuTooSmall {
        /// The negotiated MTU.
        mtu: usize,
        /// The minimum needed.
        min: usize,
    },
    /// A packet construction error.
    #[error("packet error: {0}")]
    Packet(#[from] OtaPacketError),
}

/// Client-side OTA engine: tracks the image position, the
/// negotiated chunk size, and the one-byte command sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateEngine {
    image: Vec<u8>,
    position: usize,
    chunk_len: usize,
    seq: u8,
}

impl UpdateEngine {
    /// Create an engine over `image` with the default MTU 517.
    ///
    /// # Errors
    /// Returns [`FailureKind::EmptyImage`] for empty images.
    pub fn new(image: Vec<u8>) -> Result<Self, FailureKind> {
        Self::with_mtu(image, packet::DEFAULT_MTU)
    }

    /// Create an engine with an explicit ATT MTU (the chunk size
    /// is `mtu − 3`, evidence `b.m0`).
    ///
    /// # Errors
    /// Returns [`FailureKind::MtuTooSmall`] when the MTU cannot
    /// carry a frame.
    pub fn with_mtu(image: Vec<u8>, mtu: usize) -> Result<Self, FailureKind> {
        if image.is_empty() {
            return Err(FailureKind::EmptyImage);
        }
        let chunk_len = mtu.saturating_sub(3);
        if chunk_len < 6 {
            return Err(FailureKind::MtuTooSmall { mtu, min: 9 });
        }
        Ok(Self {
            image,
            position: 0,
            chunk_len,
            seq: 0,
        })
    }

    /// The next data packet (the sequential `c.j()` form), advancing
    /// the position and the sequence number.
    ///
    /// # Errors
    /// As [`FailureKind::Packet`]; `None` when the image is fully
    /// drained (via [`Self::is_complete`], not an error).
    pub fn next_packet(&mut self) -> Result<Option<Vec<u8>>, FailureKind> {
        if self.is_complete() {
            return Ok(None);
        }
        let frame = packet::data_frame(self.seq, &self.image, self.position, self.chunk_len)?;
        self.position += frame.len() - 2;
        self.seq = packet::next_seq(self.seq);
        Ok(Some(frame))
    }

    /// A positioned (resume) packet after a reconnect: the device
    /// reports its offset and the engine jumps there, sending the
    /// next [`packet::positioned_frame`].
    ///
    /// # Errors
    /// As [`FailureKind::Packet`].
    pub fn resume_packet(&mut self, device_offset: usize) -> Result<Option<Vec<u8>>, FailureKind> {
        if device_offset >= self.image.len() {
            return Ok(None);
        }
        self.position = device_offset;
        let remaining = self.image.len() - device_offset;
        let frame = packet::positioned_frame(
            self.seq,
            &self.image,
            device_offset,
            remaining,
            self.chunk_len,
        )?;
        self.position += frame.len() - 10;
        self.seq = packet::next_seq(self.seq);
        Ok(Some(frame))
    }

    /// Transfer progress in percent (the `d.d()` formula:
    /// `position * 100 / len`).
    #[must_use]
    pub fn progress_percent(&self) -> u8 {
        u8::try_from(self.position * 100 / self.image.len()).unwrap_or(100)
    }

    /// Bytes sent so far (the `d.e()` counter).
    #[must_use]
    pub const fn position(&self) -> usize {
        self.position
    }

    /// Total image bytes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.image.len()
    }

    /// Whether the image is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.image.is_empty()
    }

    /// Whether the image is fully drained (the `d.h()` check).
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.position >= self.image.len()
    }

    /// The current command sequence byte.
    #[must_use]
    pub const fn seq(&self) -> u8 {
        self.seq
    }

    /// The image bytes (for the caller's MD5/`mdf` check).
    #[must_use]
    pub fn image(&self) -> &[u8] {
        &self.image
    }
}

#[cfg(test)]
#[allow(clippy::panic, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn drains_image_in_chunks() {
        let image = vec![5u8; 60];
        let mut e = UpdateEngine::with_mtu(image, 23).expect("engine");
        assert_eq!(e.len(), 60);
        let mut total = 0;
        while let Some(p) = e.next_packet().expect("packet") {
            assert_eq!(p[0], 0x20, "data frames");
            assert!(p.len() <= 20, "ATT payload 23-3 = 20");
            total += p.len() - 2;
        }
        assert_eq!(total, 60);
        assert!(e.is_complete());
        assert_eq!(e.progress_percent(), 100);
    }

    #[test]
    fn resume_continues_from_device_offset() {
        let image = vec![7u8; 1000];
        let mut e = UpdateEngine::with_mtu(image, 247).expect("engine");
        let p = e.resume_packet(500).expect("packet").expect("frame");
        assert_eq!(p[0], 0xA0);
        assert_eq!(&p[2..6], &500u32.to_le_bytes());
        // payload max = (247-3) - 10 = 234
        assert_eq!(e.position(), 500 + 234);
    }

    #[test]
    fn empty_image_rejected() {
        assert!(matches!(
            UpdateEngine::new(Vec::new()),
            Err(FailureKind::EmptyImage)
        ));
    }

    #[test]
    fn tiny_mtu_rejected() {
        assert!(matches!(
            UpdateEngine::with_mtu(vec![1; 10], 8),
            Err(FailureKind::MtuTooSmall { mtu: 8, min: 9 })
        ));
    }

    #[test]
    fn seq_increments_per_packet() {
        let mut e = UpdateEngine::with_mtu(vec![1u8; 100], 23).expect("engine");
        let p1 = e.next_packet().expect("p").expect("frame");
        let p2 = e.next_packet().expect("p").expect("frame");
        assert_eq!(p1[1], 0);
        assert_eq!(p2[1], 1);
    }

    #[test]
    fn progress_matches_reference_formula() {
        let mut e = UpdateEngine::with_mtu(vec![1u8; 100], 23).expect("engine");
        let _ = e.next_packet().expect("p").expect("frame");
        // 18 of 100 bytes sent.
        assert_eq!(e.progress_percent(), 18);
    }
}
