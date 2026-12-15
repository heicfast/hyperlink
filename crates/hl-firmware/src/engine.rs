//! OTA transfer state machine (Spec: PROTO-0006).
//!
//! A typed, transition-checked client-side engine. It decides *what to
//! send next* and validates *what arrives back*; the actual link I/O is
//! driven by the caller (session layer), which keeps this pure and
//! fault-injection-testable without hardware.

use thiserror::Error;

/// Engine tuning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineConfig {
    /// Chunk retries before failing.
    pub max_retries: u32,
    /// Verify-read cadence (bytes). Spec fixes 128; kept configurable
    /// only for the simulator.
    pub verify_every: usize,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            max_retries: 3,
            verify_every: 128,
        }
    }
}

/// Why a transfer failed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FailureKind {
    /// Read-back verification mismatch after retries.
    #[error("read-back verification failed at chunk {chunk}")]
    VerifyMismatch {
        /// Chunk index where verification failed.
        chunk: usize,
    },
    /// Device rejected the END frame.
    #[error("device rejected END frame")]
    EndRejected,
    /// Link lost mid-transfer.
    #[error("link lost in state {state:?}")]
    LinkLost {
        /// State at loss time.
        state: Box<EngineState>,
    },
    /// Too many consecutive chunk retries.
    #[error("retry budget exhausted at chunk {chunk}")]
    RetriesExhausted {
        /// Chunk index.
        chunk: usize,
    },
}

/// Engine states. `Dead`/`Failed` are terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineState {
    /// Freshly constructed; preflight not yet requested.
    Idle,
    /// Transfer running: `next_chunk` pending, `sent` acked.
    Transfer {
        /// Index of the chunk to send next.
        next_chunk: usize,
        /// Number of acked chunks.
        sent: usize,
    },
    /// Waiting for the read-back verification of the last block.
    Verifying {
        /// Chunk whose block must verify.
        chunk: usize,
    },
    /// All chunks acked; END frame sent, waiting for confirmation.
    Finishing,
    /// Success.
    Done,
    /// Terminal failure.
    Failed(FailureKind),
}

/// What the engine wants the link driver to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineEvent {
    /// Write this prepared packet (already CRC'd).
    SendPacket(Vec<u8>),
    /// Issue a GATT read of the OTA characteristic and compare.
    ReadBackVerify,
    /// Write the END control frame (prepared).
    SendEnd(Vec<u8>),
    /// Transfer complete.
    Finished,
    /// Transfer failed; the caller surfaces recovery guidance.
    Failed(FailureKind),
}

/// Client-side OTA engine.
///
/// Not a general state machine library: the transitions are exactly the
/// protocol's (Spec: PROTO-0006). Illegal inputs (e.g. an ack for a
/// chunk that was not sent) are rejected; the engine never panics and
/// never silently continues.
#[derive(Debug, Clone)]
pub struct UpdateEngine {
    image: Vec<u8>,
    total_chunks: usize,
    state: EngineState,
    retries: u32,
    cfg: EngineConfig,
}

impl UpdateEngine {
    /// Prepare an engine for `image` (must be non-empty and
    /// integrity-verified by the caller — MD5 per Spec: PROTO-0006).
    ///
    /// # Errors
    /// Returns [`OtaPacketError::EmptyImage`] for empty images.
    pub fn new(image: Vec<u8>) -> Result<Self, crate::OtaPacketError> {
        let total_chunks = crate::packet::chunk_count(image.len());
        if total_chunks == 0 {
            return Err(crate::OtaPacketError::EmptyImage);
        }
        Ok(Self {
            total_chunks,
            image,
            state: EngineState::Idle,
            retries: 0,
            cfg: EngineConfig::default(),
        })
    }

    /// Current state.
    #[must_use]
    pub fn state(&self) -> &EngineState {
        &self.state
    }

    /// Total chunk count.
    #[must_use]
    pub fn total_chunks(&self) -> usize {
        self.total_chunks
    }

    /// Begin the transfer (after the device acked PREPARE/START).
    /// Idempotent-safe: only valid from `Idle`.
    pub fn start(&mut self) -> Option<EngineEvent> {
        match self.state.clone() {
            EngineState::Idle => {
                self.state = EngineState::Transfer {
                    next_chunk: 0,
                    sent: 0,
                };
                self.next_event()
            }
            _ => None,
        }
    }

    /// Feed a chunk acknowledgement back into the engine.
    ///
    /// The device acks data packets; after every `verify_every` bytes the
    /// engine demands a read-back before continuing (Spec: PROTO-0006).
    pub fn on_chunk_acked(&mut self) -> Option<EngineEvent> {
        match self.state.clone() {
            EngineState::Transfer { next_chunk, sent } => {
                let acked = next_chunk;
                let sent = sent + 1;
                let bytes_written = acked
                    .saturating_add(1)
                    .saturating_mul(crate::packet::CHUNK_LEN);
                if bytes_written % self.cfg.verify_every == 0 && acked + 1 < self.total_chunks {
                    self.state = EngineState::Verifying { chunk: acked };
                    return Some(EngineEvent::ReadBackVerify);
                }
                if acked + 1 >= self.total_chunks {
                    self.state = EngineState::Finishing;
                    let end = crate::packet::ota_end_frame(
                        u16::try_from(self.total_chunks - 1).unwrap_or(u16::MAX),
                    );
                    return Some(EngineEvent::SendEnd(end.to_vec()));
                }
                self.state = EngineState::Transfer {
                    next_chunk: acked + 1,
                    sent,
                };
                self.next_event()
            }
            _ => None,
        }
    }

    /// Feed the read-back comparison result.
    pub fn on_verify(&mut self, ok: bool) -> Option<EngineEvent> {
        match self.state.clone() {
            EngineState::Verifying { chunk } => {
                if ok {
                    self.retries = 0;
                    self.state = EngineState::Transfer {
                        next_chunk: chunk + 1,
                        sent: chunk + 1,
                    };
                    self.next_event()
                } else {
                    self.retries += 1;
                    if self.retries > self.cfg.max_retries {
                        self.state = EngineState::Failed(FailureKind::VerifyMismatch { chunk });
                        Some(EngineEvent::Failed(FailureKind::VerifyMismatch { chunk }))
                    } else {
                        // Re-send the block from the failed chunk.
                        self.state = EngineState::Transfer {
                            next_chunk: chunk,
                            sent: chunk,
                        };
                        self.next_event()
                    }
                }
            }
            _ => None,
        }
    }

    /// The device confirmed the END frame.
    pub fn on_end_acked(&mut self) -> Option<EngineEvent> {
        match self.state.clone() {
            EngineState::Finishing => {
                self.state = EngineState::Done;
                Some(EngineEvent::Finished)
            }
            _ => None,
        }
    }

    /// The device rejected the END frame (or the reboot never came).
    pub fn on_end_rejected(&mut self) -> Option<EngineEvent> {
        if matches!(self.state, EngineState::Finishing) {
            self.state = EngineState::Failed(FailureKind::EndRejected);
            Some(EngineEvent::Failed(FailureKind::EndRejected))
        } else {
            None
        }
    }

    /// Link was lost; terminal.
    pub fn on_link_lost(&mut self) -> Option<EngineEvent> {
        let state = self.state.clone();
        if matches!(state, EngineState::Done | EngineState::Failed(_)) {
            return None;
        }
        self.state = EngineState::Failed(FailureKind::LinkLost {
            state: Box::new(state.clone()),
        });
        Some(EngineEvent::Failed(FailureKind::LinkLost {
            state: Box::new(state),
        }))
    }

    fn next_event(&mut self) -> Option<EngineEvent> {
        match self.state.clone() {
            EngineState::Transfer { next_chunk, .. } => {
                let pkt = crate::packet::ota_packet(&self.image, next_chunk).ok()?;
                Some(EngineEvent::SendPacket(pkt.to_vec()))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine(image_len: usize) -> UpdateEngine {
        UpdateEngine::new(vec![0xA5u8; image_len]).expect("non-empty")
    }

    #[test]
    fn rejects_empty_image() {
        assert!(UpdateEngine::new(vec![]).is_err());
    }

    #[test]
    fn happy_path_single_chunk() {
        let mut e = engine(16);
        let first = e.start().expect("start");
        assert!(matches!(first, EngineEvent::SendPacket(_)));
        let end = e.on_chunk_acked().expect("end follows last chunk");
        assert!(matches!(end, EngineEvent::SendEnd(_)));
        assert!(matches!(e.state(), EngineState::Finishing));
        assert!(matches!(e.on_end_acked(), Some(EngineEvent::Finished)));
        assert_eq!(e.state(), &EngineState::Done);
    }

    #[test]
    fn verify_every_128_bytes() {
        // 128 bytes / 16 = 8 chunks; verify after chunk 7 (index 7).
        let mut e = engine(256);
        assert!(e.start().is_some());
        for i in 0..7 {
            assert!(
                matches!(e.on_chunk_acked(), Some(EngineEvent::SendPacket(_))),
                "chunk {i}"
            );
        }
        assert!(matches!(
            e.on_chunk_acked(),
            Some(EngineEvent::ReadBackVerify)
        ));
        assert!(matches!(
            e.on_verify(true),
            Some(EngineEvent::SendPacket(_))
        ));
    }

    #[test]
    fn verify_failure_retries_then_fails() {
        let mut e = engine(256);
        e.start().expect("start");
        for _ in 0..8 {
            let _ = e.on_chunk_acked();
        }
        let mut failures = 0;
        loop {
            match e.on_verify(false) {
                Some(EngineEvent::SendPacket(_)) => {
                    // retry re-sent the block; ack it, then fail verify again
                    let _ = e.on_chunk_acked();
                }
                Some(EngineEvent::Failed(FailureKind::VerifyMismatch { .. })) => {
                    failures += 1;
                    break;
                }
                _ => unreachable!("unexpected event"),
            }
        }
        assert_eq!(failures, 1);
        assert!(matches!(e.state(), EngineState::Failed(_)));
    }

    #[test]
    fn link_lost_is_terminal_with_recovery_info() {
        let mut e = engine(64);
        e.start().expect("start");
        let ev = e.on_link_lost().expect("fails");
        assert!(matches!(
            ev,
            EngineEvent::Failed(FailureKind::LinkLost { .. })
        ));
        // Further events are inert.
        assert!(e.on_chunk_acked().is_none());
    }

    #[test]
    fn illegal_transitions_rejected() {
        let mut e = engine(32);
        // Ack before start: ignored.
        assert!(e.on_chunk_acked().is_none());
        assert_eq!(e.state(), &EngineState::Idle);
        // END ack before finishing: ignored.
        assert!(e.on_end_acked().is_none());
    }
}
