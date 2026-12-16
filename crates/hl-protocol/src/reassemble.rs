//! Multi-frame reply reassembly (Spec: PROTO-0004; evidence: reference
//! `b1.j` / `b1.o`).
//!
//! Replies to the same request command arrive as one or more `0x19`
//! frames. The reference accumulates the payload of every frame into a
//! per-command cache and considers the reply complete once the cache
//! holds at least the announced size (`b1.o`: `size <= cacheLength`).
//!
//! Two payload forms exist (evidence `b1.j`, the `setCache`/`setSize`
//! branches):
//!
//! * **normal** — first payload byte announces the expected total
//!   cache size, the rest is data. Used by everything not listed as a
//!   stream code.
//! * **stream** — the whole payload is data and the expected size is
//!   the payload length itself. Applies to the twenty codes listed in
//!   `STREAM_WHEN_LONG` whenever the payload is longer than two bytes,
//!   and always to the three codes in `ALWAYS_STREAM` (evidence:
//!   the reference's literal code list `152, 154, 165, 164, 166, 167,
//!   179, 180, 52, 51, 181, 53, 54, 183, 55, 177, 49, 178, 50, 147`
//!   with `2 < length`, plus `182`, `168`, `176` unconditional).
//!
//! An overflow append (more data than the announced size) is dropped by
//! the reference's bounded cache (`setCache` throws and the frame is
//! ignored); this module mirrors that behaviour.

use std::collections::HashMap;

/// Reply codes whose payloads are pure data (no leading size byte) once
/// the payload exceeds two bytes. Evidence: `b1.j`.
const STREAM_WHEN_LONG: [u8; 20] = [
    152, 154, 147, 49, 50, 51, 52, 53, 54, 55, 164, 165, 166, 167, 177, 178, 179, 180, 181, 183,
];

/// Reply codes that are *always* in stream form regardless of length.
/// Evidence: `b1.j` (`182 == i5 || 168 == i5 || 176 == i5`).
const ALWAYS_STREAM: [u8; 3] = [168, 176, 182];

/// One pending multi-frame reply.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Pending {
    /// Announced total cache size (`size` in `CodeBean`).
    size: usize,
    /// Accumulated data (`cache` in `CodeBean`).
    cache: Vec<u8>,
}

/// Outcome of feeding one reply frame to a [`ReplyAssembler`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeedOutcome {
    /// The frame was dropped (overflow append against the announced
    /// size); the caller keeps waiting, exactly like the reference's
    /// silently-ignored `setCache` fault.
    Dropped,
    /// More frames are expected before the reply is complete.
    Pending,
    /// The reply is complete; carries the assembled cache.
    Complete(Vec<u8>),
}

/// Accumulates `0x19` reply payloads per request command, mirroring the
/// reference's `CodeBean` cache rules.
///
/// The caller feeds every matching reply frame's payload; [`ReplyAssembler::feed`]
/// returns the assembled cache exactly when the reference's completeness
/// check (`b1.o`) would pass.
#[derive(Debug, Default)]
pub struct ReplyAssembler {
    pending: HashMap<u8, Pending>,
}

impl ReplyAssembler {
    /// Create an empty assembler.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the given request command's reply is currently being
    /// reassembled (partial data cached).
    #[must_use]
    pub fn is_pending(&self, request_cmd: u8) -> bool {
        self.pending.contains_key(&request_cmd)
    }

    /// Feed one reply frame payload for `request_cmd`.
    ///
    /// The returned outcome mirrors the reference's `b1.j`/`b1.o`
    /// behaviour: [`FeedOutcome::Complete`] when the assembled cache is
    /// ready (the pending entry is consumed), [`FeedOutcome::Pending`]
    /// when more frames are expected, [`FeedOutcome::Dropped`] when the
    /// payload was rejected by the bounded-cache rule (overflow).
    pub fn feed(&mut self, request_cmd: u8, payload: &[u8]) -> FeedOutcome {
        if let Some(p) = self.pending.get_mut(&request_cmd) {
            // Follow-up frame: append at the current cache length. The
            // reference's bounded cache drops appends that would exceed
            // the announced size (`setCache` throws; the frame is
            // ignored), which we mirror rather than truncate.
            if p.cache.len() + payload.len() > p.size {
                return FeedOutcome::Dropped;
            }
            p.cache.extend_from_slice(payload);
            if p.cache.len() >= p.size {
                let done = self.pending.remove(&request_cmd).unwrap_or(Pending {
                    size: 0,
                    cache: Vec::new(),
                });
                return FeedOutcome::Complete(done.cache);
            }
            return FeedOutcome::Pending;
        }
        // First frame for this command.
        let (size, data) = if ALWAYS_STREAM.contains(&request_cmd)
            || (STREAM_WHEN_LONG.contains(&request_cmd) && payload.len() > 2)
        {
            (payload.len(), payload)
        } else if let Some((&size_byte, rest)) = payload.split_first() {
            // Normal form: first byte announces the expected total.
            (usize::from(size_byte), rest)
        } else {
            // The reference would fault reading the size byte here
            // (`iArr[0]` on an empty array); the device never does this
            // for normal-form codes. Treat as an immediate empty reply.
            (0, payload)
        };
        if data.len() >= size {
            // Complete within the first frame; nothing stays pending.
            return FeedOutcome::Complete(data.to_vec());
        }
        self.pending.insert(
            request_cmd,
            Pending {
                size,
                cache: data.to_vec(),
            },
        );
        FeedOutcome::Pending
    }

    /// Drop any partial state for `request_cmd` (used by the ack family,
    /// which unconditionally clears the pending entry per the reference
    /// `T0`/`L0`/`P0`/`U0` handlers).
    pub fn clear(&mut self, request_cmd: u8) {
        self.pending.remove(&request_cmd);
    }
}

#[cfg(test)]
#[allow(clippy::panic, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::reassemble::FeedOutcome;

    #[test]
    fn ack_completes_first_frame() {
        let mut a = ReplyAssembler::new();
        // Normal form: size byte 0, no data.
        assert_eq!(a.feed(0x93, &[0x00]), FeedOutcome::Complete(Vec::new()));
        assert!(!a.is_pending(0x93));
    }

    #[test]
    fn normal_form_accumulates_across_frames() {
        let mut a = ReplyAssembler::new();
        // Announced size 4, first chunk carries 1 byte.
        assert_eq!(a.feed(0x90, &[0x04, 0x41]), FeedOutcome::Pending);
        assert!(a.is_pending(0x90));
        // Second chunk carries the remaining 3.
        assert_eq!(
            a.feed(0x90, &[0x42, 0x43, 0x44]),
            FeedOutcome::Complete(vec![0x41, 0x42, 0x43, 0x44])
        );
    }

    #[test]
    fn stream_form_uses_whole_payload() {
        let mut a = ReplyAssembler::new();
        // 0x98 with a 3-byte payload: stream form (no size byte).
        assert_eq!(
            a.feed(0x98, &[1, 2, 3]),
            FeedOutcome::Complete(vec![1, 2, 3])
        );
        // 0x98 with a 2-byte payload: NOT stream (length <= 2) — normal
        // form, size byte 2, 1 data byte, incomplete.
        let mut b = ReplyAssembler::new();
        assert_eq!(b.feed(0x98, &[0x02, 0xAA]), FeedOutcome::Pending);
        assert!(b.is_pending(0x98));
    }

    #[test]
    fn always_stream_codes_short_payload() {
        let mut a = ReplyAssembler::new();
        // 0xB0 is always stream: even a 1-byte payload is pure data.
        assert_eq!(a.feed(0xB0, &[0x05]), FeedOutcome::Complete(vec![0x05]));
    }

    #[test]
    fn overflow_append_is_dropped_not_truncated() {
        let mut a = ReplyAssembler::new();
        assert_eq!(a.feed(0x90, &[0x02, 0x41]), FeedOutcome::Pending);
        // Announced 2 bytes total; 2 more would overflow -> dropped.
        assert_eq!(a.feed(0x90, &[0x42, 0x43]), FeedOutcome::Dropped);
        // State unchanged: still expecting one more byte.
        assert_eq!(
            a.feed(0x90, &[0x42]),
            FeedOutcome::Complete(vec![0x41, 0x42])
        );
    }

    #[test]
    fn codes_track_independently() {
        let mut a = ReplyAssembler::new();
        assert_eq!(a.feed(0x9A, &[0x03, 0x01]), FeedOutcome::Pending);
        assert_eq!(
            a.feed(0x98, &[0x01, 0x07]),
            FeedOutcome::Complete(vec![0x07])
        );
        assert_eq!(
            a.feed(0x9A, &[0x02, 0x03]),
            FeedOutcome::Complete(vec![0x01, 0x02, 0x03])
        );
    }

    #[test]
    fn clear_drops_partial() {
        let mut a = ReplyAssembler::new();
        assert_eq!(a.feed(0x90, &[0x09, 0x41]), FeedOutcome::Pending);
        a.clear(0x90);
        assert!(!a.is_pending(0x90));
        // After clear, a new frame starts fresh.
        assert_eq!(
            a.feed(0x90, &[0x01, 0x42]),
            FeedOutcome::Complete(vec![0x42])
        );
    }

    #[test]
    fn empty_normal_payload_is_immediate_empty() {
        let mut a = ReplyAssembler::new();
        // Ack family replies can be empty; treated as an empty reply.
        assert_eq!(a.feed(0x1A, &[]), FeedOutcome::Complete(Vec::new()));
    }
}
