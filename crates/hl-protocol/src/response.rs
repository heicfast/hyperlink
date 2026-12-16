//! Reply parsing (Spec: PROTO-0004; evidence: reference `b1.e1`).
//!
//! Replies arrive in the `0x19` response container with the request's
//! echoed seq byte; the *payload semantics* depend on the ORIGINAL
//! REQUEST's command byte. This module parses those payloads into
//! typed facts. Byte positions below are payload indices (frame index
//! minus 4).

/// Errors from reply parsing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ResponseError {
    /// Payload shorter than the evidenced minimum for this reply kind.
    #[error("reply payload too short: {len} bytes, need {min}")]
    TooShort {
        /// Actual length.
        len: usize,
        /// Evidenced minimum.
        min: usize,
    },
}

/// Mode/storage negotiation facts (request cmd `0x97`, reference `e1`
/// case 151, evidence EV-C-06).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModeNegotiation {
    /// Storage model (payload byte 2, `setStorge_model`).
    pub storage_model: u8,
    /// Short reply form (total frame 8 bytes): no capability byte.
    pub short_form: bool,
    /// Capability bit (payload byte 3 LSB; only long form).
    pub capability: Option<u8>,
    /// Cast type (payload byte 4 MSB → 0/1; only frames ≥ 12 bytes).
    pub cast_type: Option<u8>,
    /// Cast X ratio (payload byte 5).
    pub cast_x_ratio: Option<u8>,
    /// Cast Y ratio (payload byte 6).
    pub cast_y_ratio: Option<u8>,
}

impl ModeNegotiation {
    /// Parse from the reply payload (evidence `b1.e1` case 151).
    ///
    /// # Errors
    /// [`ResponseError::TooShort`] when the payload lacks byte 2.
    // Names mirror the reference accessors (setCastType / XRatio /
    // YRatio); indexing below is bounds-proven by the length checks.
    #[allow(clippy::similar_names, clippy::indexing_slicing)]
    pub fn parse(payload: &[u8]) -> Result<Self, ResponseError> {
        if payload.len() < 3 {
            return Err(ResponseError::TooShort {
                len: payload.len(),
                min: 3,
            });
        }
        let short_form = payload.len() == 3;
        let capability = if short_form {
            None
        } else {
            Some(payload[3] & 1)
        };
        let (cast_type, cast_x_ratio, cast_y_ratio) = if payload.len() >= 7 {
            (
                Some((payload[4] >> 7) & 1),
                Some(payload[5]),
                Some(payload[6]),
            )
        } else {
            (None, None, None)
        };
        Ok(Self {
            storage_model: payload[2],
            short_form,
            capability,
            cast_type,
            cast_x_ratio,
            cast_y_ratio,
        })
    }
}

/// A parsed device reply, dispatched on the original request's command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// Ping acknowledged (request `0x91`).
    PingAck,
    /// Mode/storage negotiation (request `0x97`).
    ModeNegotiation(ModeNegotiation),
    /// Setting write confirmed (request `0x93`).
    SettingAck,
    /// Chunk-stream progress (requests `0x31`–`0x37`; the stream id
    /// matches the reference `l(0..=4)` callbacks).
    ChunkProgress {
        /// Reference stream index (0 = `0x33`, 1 = `0x34`, 2 = `0x35`,
        /// 3 = `0x36`, 4 = `0x37`).
        stream: u8,
    },
    /// Generic acknowledgement (payload carries no typed facts).
    Generic {
        /// The original request's command byte.
        request_cmd: u8,
    },
}

impl Reply {
    /// Parse a reply payload given the ORIGINAL request's command byte
    /// (correlation rule, Spec: PROTO-0004).
    ///
    /// # Errors
    /// [`ResponseError::TooShort`] for truncated negotiation payloads.
    pub fn parse(request_cmd: u8, payload: &[u8]) -> Result<Self, ResponseError> {
        match request_cmd {
            0x91 => Ok(Self::PingAck),
            0x97 => Ok(Self::ModeNegotiation(ModeNegotiation::parse(payload)?)),
            0x93 => Ok(Self::SettingAck),
            0x33 => Ok(Self::ChunkProgress { stream: 0 }),
            0x34 => Ok(Self::ChunkProgress { stream: 1 }),
            0x35 => Ok(Self::ChunkProgress { stream: 2 }),
            0x36 => Ok(Self::ChunkProgress { stream: 3 }),
            0x37 => Ok(Self::ChunkProgress { stream: 4 }),
            other => Ok(Self::Generic { request_cmd: other }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_negotiation_form() {
        // Total frame 8 bytes => payload 3: storage model at index 2.
        let n = ModeNegotiation::parse(&[0x01, 0x02, 0x08]).expect("parses");
        assert_eq!(n.storage_model, 8);
        assert!(n.short_form);
        assert_eq!(n.capability, None);
    }

    #[test]
    fn long_negotiation_form_with_cast() {
        // payload[3] bit0 = capability; payload[4] MSB = castType;
        // payload[5]/[6] = X/Y ratios.
        let n =
            ModeNegotiation::parse(&[0x01, 0x02, 0x09, 0x01, 0x80, 0x0A, 0x14]).expect("parses");
        assert!(!n.short_form);
        assert_eq!(n.capability, Some(1));
        assert_eq!(n.cast_type, Some(1));
        assert_eq!(n.cast_x_ratio, Some(10));
        assert_eq!(n.cast_y_ratio, Some(20));
    }

    #[test]
    fn cast_type_uses_msb_only() {
        let n = ModeNegotiation::parse(&[0, 0, 9, 0, 0x7F, 1, 2]).expect("parses");
        assert_eq!(n.cast_type, Some(0));
    }

    #[test]
    fn too_short_negotiation_rejected() {
        assert_eq!(
            ModeNegotiation::parse(&[1, 2]),
            Err(ResponseError::TooShort { len: 2, min: 3 })
        );
    }

    #[test]
    fn reply_dispatch_by_request_cmd() {
        assert_eq!(Reply::parse(0x91, &[]), Ok(Reply::PingAck));
        assert_eq!(Reply::parse(0x93, &[0x04]), Ok(Reply::SettingAck));
        assert_eq!(
            Reply::parse(0x36, &[]),
            Ok(Reply::ChunkProgress { stream: 3 })
        );
        assert_eq!(
            Reply::parse(0x18, &[1, 2]),
            Ok(Reply::Generic { request_cmd: 0x18 })
        );
        let m = Reply::parse(0x97, &[1, 2, 8]).expect("parses");
        assert!(matches!(m, Reply::ModeNegotiation(_)));
    }
}
