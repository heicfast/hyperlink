//! Reply parsing (Spec: PROTO-0004; evidence: reference `b1.e1`).
//!
//! Replies arrive in the `0x19` response container with the request's
//! echoed seq byte; the *payload semantics* depend on the ORIGINAL
//! REQUEST's command byte. This module parses those payloads into
//! typed facts. Byte positions below are payload/cache indices (frame
//! index minus 4).
//!
//! Data-bearing commands reply over MULTIPLE frames accumulated by
//! [`crate::reassemble::ReplyAssembler`]; `parse_assembled` consumes
//! the assembled cache, `parse` consumes single-frame (ack/negotiation)
//! payloads.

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
    /// A record-oriented reply carried a cache whose length is not a
    /// multiple of the evidenced record size.
    #[error("record cache of {len} bytes is not a multiple of {rec} byte records")]
    NotRecordSized {
        /// Actual length.
        len: usize,
        /// Evidenced record size in bytes.
        rec: usize,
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

/// One enumerated macro-slot entry from the `0xA7` header form
/// (evidence `b1.I0`: low four bits index, MSB flag, zero terminates).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroSlotEntry {
    /// Slot index (low 4 bits of the byte).
    pub slot: u8,
    /// Flag bit (MSB of the byte; reference keeps the string flag).
    pub flag: bool,
}

/// A parsed device reply, dispatched on the original request's command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// Ping acknowledged (request `0x91`).
    PingAck,
    /// Handshake reply with the device profile (request `0x91`; the
    /// six-plus-byte form, reference `b1.S0`).
    Handshake(crate::device::DeviceProfile),
    /// Mode/storage negotiation (request `0x97`).
    ModeNegotiation(ModeNegotiation),
    /// Setting value(s) read (request `0x93`; reference `k0` delivers
    /// the assembled cache to the settings UI).
    SettingValue {
        /// Assembled setting bytes.
        value: Vec<u8>,
    },
    /// Chunk-stream progress (requests `0x31`–`0x37`; the stream id
    /// matches the reference `l(0..=4)` callbacks).
    ChunkProgress {
        /// Reference stream index (0 = `0x33`, 1 = `0x34`, 2 = `0x35`,
        /// 3 = `0x36`, 4 = `0x37`).
        stream: u8,
    },
    /// Slot read acknowledged (request `0x1A`; reference `T0` — the
    /// per-slot series completes in the app layer).
    SlotReadAck,
    /// Config-space reply (request `0x1D`; reference `s0` delivers the
    /// assembled cache, with byte 8 stored as the version field).
    ConfigReply {
        /// Assembled reply cache.
        payload: Vec<u8>,
        /// Version field (cache byte 8; `None` when the cache is
        /// shorter than 9 bytes).
        version: Option<u8>,
    },
    /// Connection leave acknowledged (request `0x1E`; reference `L0`).
    LeaveAck,
    /// Device name read (request `0x90`; reference `F0` decodes the
    /// cache with `d.f`: per-int char truncation to a byte, UTF-8).
    DeviceName {
        /// Decoded device name (lossy on invalid UTF-8, like the
        /// reference's `new String(bArr, "UTF-8")`).
        name: String,
    },
    /// Button-map read (request `0x98`; reference `H0`/`E0`).
    ButtonMapRead {
        /// Count form (cache exactly 1 byte) or 5-byte records.
        form: ButtonMapForm,
    },
    /// Layout/3D data read (request `0x9A`; reference `G0`/`C0`).
    LayoutRead {
        /// Count form (cache exactly 1 byte) or per-button 3D data.
        form: LayoutForm,
    },
    /// Turbo data read (request `0xA5`; reference `y0`/`R0`).
    TurboRead {
        /// Count form or per-button turbo data.
        form: TurboForm,
    },
    /// Slide-screen data read (request `0xA6`; reference `J0`/`Q0`).
    SlideScreenRead {
        /// Count form or per-button slide-screen data.
        form: SlideScreenForm,
    },
    /// Macro slot enumeration / data (request `0xA7`; reference
    /// `I0`/`K0`).
    MacroRead {
        /// 9-byte header form or per-slot macro data.
        form: MacroForm,
    },
    /// Editor operation acknowledgement (requests `0xB0`–`0xB7`;
    /// reference dispatches on the app's operation mode — the raw
    /// cache is surfaced for that layer).
    OpAck {
        /// Assembled reply cache.
        payload: Vec<u8>,
    },
    /// Generic acknowledgement (payload carries no typed facts).
    Generic {
        /// The original request's command byte.
        request_cmd: u8,
    },
}

/// Button-map reply forms (request `0x98`, reference `H0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ButtonMapForm {
    /// Total record count (single cached byte; the app then reads the
    /// map in three-record batches).
    Count(u8),
    /// Button records of 5 bytes each (reference `E0`, one
    /// `ButtonBean` per record).
    Records(Vec<[u8; 5]>),
}

/// Layout/3D reply forms (request `0x9A`, reference `G0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutForm {
    /// Layout count (single cached byte; the app then queries each).
    Count(u8),
    /// Per-button 3D data (reference `C0`: button index = first byte
    /// minus 128).
    Button3D {
        /// Button index (first cache byte − 128).
        button: u8,
        /// Remaining cache bytes.
        data: Vec<u8>,
    },
}

/// Turbo reply forms (request `0xA5`, reference `y0`/`R0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurboForm {
    /// Turbo record count.
    Count(u8),
    /// Per-button turbo data (button index = first byte − 128).
    Data {
        /// Button index (first cache byte − 128).
        button: u8,
        /// Remaining cache bytes.
        data: Vec<u8>,
    },
}

/// Slide-screen reply forms (request `0xA6`, reference `J0`/`Q0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlideScreenForm {
    /// Slide-screen record count.
    Count(u8),
    /// Per-button slide-screen data (button index = low 5 bits of the
    /// first byte).
    Data {
        /// Button index (low 5 bits of the first cache byte).
        button: u8,
        /// Remaining cache bytes.
        data: Vec<u8>,
    },
}

/// Macro reply forms (request `0xA7`, reference `I0`/`K0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacroForm {
    /// 9-byte enumeration header (reference `I0`): byte 1 both seeds
    /// the count and is the first entry; entries are (slot, flag)
    /// pairs until a zero slot.
    Header {
        /// First data byte (reference `U`).
        first: u8,
        /// Parsed (slot, flag) entries from bytes 1..9.
        entries: Vec<MacroSlotEntry>,
    },
    /// Per-slot macro data (reference `K0`: slot = low 5 bits of the
    /// first byte; records of 5 bytes hold XY-and-time data).
    Data {
        /// Macro slot (low 5 bits of the first cache byte).
        slot: u8,
        /// Remaining cache bytes (XY/time records of 5 bytes).
        data: Vec<u8>,
    },
}

impl Reply {
    /// Parse a single-frame reply payload given the ORIGINAL request's
    /// command byte (correlation rule, Spec: PROTO-0004).
    ///
    /// # Errors
    /// [`ResponseError::TooShort`] for truncated negotiation payloads.
    pub fn parse(request_cmd: u8, payload: &[u8]) -> Result<Self, ResponseError> {
        match request_cmd {
            // The 0x91 reply carries the device profile when it has
            // the six identity bytes (reference `b1.S0`); a bare ack
            // answers with an empty payload.
            0x91 => Ok(match crate::device::DeviceProfile::parse(payload) {
                Some(profile) => Self::Handshake(profile),
                None => Self::PingAck,
            }),
            0x97 => Ok(Self::ModeNegotiation(ModeNegotiation::parse(payload)?)),
            0x33 => Ok(Self::ChunkProgress { stream: 0 }),
            0x34 => Ok(Self::ChunkProgress { stream: 1 }),
            0x35 => Ok(Self::ChunkProgress { stream: 2 }),
            0x36 => Ok(Self::ChunkProgress { stream: 3 }),
            0x37 => Ok(Self::ChunkProgress { stream: 4 }),
            other => Ok(Self::Generic { request_cmd: other }),
        }
    }

    /// Parse the ASSEMBLED reply cache for data-bearing request codes
    /// (see [`crate::reassemble::ReplyAssembler`]).
    ///
    /// # Errors
    /// [`ResponseError::TooShort`] / [`ResponseError::NotRecordSized`]
    /// for malformed caches.
    pub fn parse_assembled(request_cmd: u8, cache: &[u8]) -> Result<Self, ResponseError> {
        match request_cmd {
            0x1A => Ok(Self::SlotReadAck),
            0x1D => Ok(Self::ConfigReply {
                version: cache.get(8).copied(),
                payload: cache.to_vec(),
            }),
            0x1E => Ok(Self::LeaveAck),
            0x90 => Ok(Self::DeviceName {
                // Reference `d.f`: int → char → byte, then UTF-8
                // (invalid sequences become replacement chars).
                name: String::from_utf8_lossy(cache).into_owned(),
            }),
            0x93 => Ok(Self::SettingValue {
                value: cache.to_vec(),
            }),
            0x98 => parse_button_map(cache),
            0x9A => match cache {
                [n] => Ok(Self::LayoutRead {
                    form: LayoutForm::Count(*n),
                }),
                [b, rest @ ..] => Ok(Self::LayoutRead {
                    form: LayoutForm::Button3D {
                        button: b.wrapping_sub(128),
                        data: rest.to_vec(),
                    },
                }),
                [] => Err(ResponseError::TooShort { len: 0, min: 1 }),
            },
            0xA5 => match cache {
                [n] => Ok(Self::TurboRead {
                    form: TurboForm::Count(*n),
                }),
                [b, rest @ ..] => Ok(Self::TurboRead {
                    form: TurboForm::Data {
                        button: b.wrapping_sub(128),
                        data: rest.to_vec(),
                    },
                }),
                [] => Err(ResponseError::TooShort { len: 0, min: 1 }),
            },
            0xA6 => match cache {
                [n] => Ok(Self::SlideScreenRead {
                    form: SlideScreenForm::Count(*n),
                }),
                [b, rest @ ..] => Ok(Self::SlideScreenRead {
                    form: SlideScreenForm::Data {
                        button: b & 0x1F,
                        data: rest.to_vec(),
                    },
                }),
                [] => Err(ResponseError::TooShort { len: 0, min: 1 }),
            },
            0xA7 => parse_macro(cache),
            0xB0..=0xB7 => Ok(Self::OpAck {
                payload: cache.to_vec(),
            }),
            other => Self::parse(other, cache),
        }
    }
}

/// Button-map reply (request `0x98`): count form or 5-byte records.
fn parse_button_map(cache: &[u8]) -> Result<Reply, ResponseError> {
    if let [n] = cache {
        return Ok(Reply::ButtonMapRead {
            form: ButtonMapForm::Count(*n),
        });
    }
    if cache.is_empty() || !cache.len().is_multiple_of(5) {
        return Err(ResponseError::NotRecordSized {
            len: cache.len(),
            rec: 5,
        });
    }
    Ok(Reply::ButtonMapRead {
        form: ButtonMapForm::Records(cache.as_chunks::<5>().0.to_vec()),
    })
}

/// Macro reply (request `0xA7`): 9-byte enumeration header or slot data.
fn parse_macro(cache: &[u8]) -> Result<Reply, ResponseError> {
    if cache.len() == 9 {
        // Reference `I0`: `U = cache[1]`, and the entry walk starts at
        // the same byte (index 1): slot = low 4 bits, flag = MSB, a
        // zero slot terminates.
        let Some(tail) = cache.get(1..) else {
            return Err(ResponseError::TooShort { len: 0, min: 1 });
        };
        let Some((&first, _)) = tail.split_first() else {
            return Err(ResponseError::TooShort { len: 0, min: 1 });
        };
        let mut entries = Vec::new();
        for &b in tail {
            let slot = b & 0x0F;
            if slot == 0 {
                break;
            }
            entries.push(MacroSlotEntry {
                slot,
                flag: b & 0x80 != 0,
            });
        }
        return Ok(Reply::MacroRead {
            form: MacroForm::Header { first, entries },
        });
    }
    match cache {
        [b, rest @ ..] => Ok(Reply::MacroRead {
            form: MacroForm::Data {
                slot: b & 0x1F,
                data: rest.to_vec(),
            },
        }),
        [] => Err(ResponseError::TooShort { len: 0, min: 1 }),
    }
}

#[cfg(test)]
#[allow(clippy::panic, clippy::expect_used)]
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

    #[test]
    fn setting_query_carries_its_value() {
        assert_eq!(
            Reply::parse_assembled(0x93, &[0x2A]),
            Ok(Reply::SettingValue { value: vec![0x2A] })
        );
    }

    // ---- assembled (multi-frame data) replies ----

    #[test]
    fn config_reply_carries_version_byte() {
        let cache = [0u8, 0, 0, 0, 0, 0, 0, 0, 0x42];
        let r = Reply::parse_assembled(0x1D, &cache).expect("parses");
        assert_eq!(
            r,
            Reply::ConfigReply {
                payload: cache.to_vec(),
                version: Some(0x42)
            }
        );
        // Shorter cache: version unknown.
        let r = Reply::parse_assembled(0x1D, &[1, 2, 3]).expect("parses");
        assert_eq!(
            r,
            Reply::ConfigReply {
                payload: vec![1, 2, 3],
                version: None
            }
        );
    }

    #[test]
    fn device_name_decodes_like_reference() {
        // d.f: ints -> chars -> bytes -> UTF-8. ASCII round-trips.
        let r = Reply::parse_assembled(0x90, &[0x41, 0x42, 0x43]).expect("parses");
        assert_eq!(
            r,
            Reply::DeviceName {
                name: "ABC".to_owned()
            }
        );
        // Invalid UTF-8 becomes replacement characters (reference
        // `new String(bArr, "UTF-8")` behaviour).
        let r = Reply::parse_assembled(0x90, &[0xFF, 0xFE]).expect("parses");
        match r {
            Reply::DeviceName { name } => assert!(name.contains('\u{FFFD}')),
            other => panic!("wrong variant: {other:?}"),
        }
    }

    #[test]
    fn button_map_count_and_records() {
        let r = Reply::parse_assembled(0x98, &[7]).expect("parses");
        assert_eq!(
            r,
            Reply::ButtonMapRead {
                form: ButtonMapForm::Count(7)
            }
        );
        let r = Reply::parse_assembled(0x98, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]).expect("parses");
        assert_eq!(
            r,
            Reply::ButtonMapRead {
                form: ButtonMapForm::Records(vec![[1, 2, 3, 4, 5], [6, 7, 8, 9, 10]])
            }
        );
        // 4-byte cache is neither count nor records.
        assert!(matches!(
            Reply::parse_assembled(0x98, &[1, 2, 3, 4]),
            Err(ResponseError::NotRecordSized { len: 4, rec: 5 })
        ));
    }

    #[test]
    fn layout_and_turbo_forms() {
        let r = Reply::parse_assembled(0x9A, &[9]).expect("parses");
        assert_eq!(
            r,
            Reply::LayoutRead {
                form: LayoutForm::Count(9)
            }
        );
        // Button 3 = first byte 128 + 3.
        let r = Reply::parse_assembled(0x9A, &[131, 1, 2, 3]).expect("parses");
        assert_eq!(
            r,
            Reply::LayoutRead {
                form: LayoutForm::Button3D {
                    button: 3,
                    data: vec![1, 2, 3]
                }
            }
        );
        let r = Reply::parse_assembled(0xA5, &[130, 9, 9]).expect("parses");
        assert_eq!(
            r,
            Reply::TurboRead {
                form: TurboForm::Data {
                    button: 2,
                    data: vec![9, 9]
                }
            }
        );
        assert!(matches!(
            Reply::parse_assembled(0x9A, &[]),
            Err(ResponseError::TooShort { len: 0, min: 1 })
        ));
    }

    #[test]
    fn slide_screen_uses_low_five_bits() {
        let r = Reply::parse_assembled(0xA6, &[0x23, 0xAA]).expect("parses");
        // 0x23 & 0x1F = 3.
        assert_eq!(
            r,
            Reply::SlideScreenRead {
                form: SlideScreenForm::Data {
                    button: 3,
                    data: vec![0xAA]
                }
            }
        );
        let r = Reply::parse_assembled(0xA6, &[5]).expect("parses");
        assert_eq!(
            r,
            Reply::SlideScreenRead {
                form: SlideScreenForm::Count(5)
            }
        );
    }

    #[test]
    fn macro_header_and_data_forms() {
        // 9-byte header: byte 1 seeds entries, slot = low 4 bits,
        // flag = MSB, zero slot terminates the walk.
        let mut header = [0u8; 9];
        header[1] = 0x81; // slot 1, flag set
        header[2] = 0x02; // slot 2, no flag
        header[3] = 0x00; // terminator
        header[4] = 0x03; // beyond terminator: ignored
        let r = Reply::parse_assembled(0xA7, &header).expect("parses");
        assert_eq!(
            r,
            Reply::MacroRead {
                form: MacroForm::Header {
                    first: 0x81,
                    entries: vec![
                        MacroSlotEntry {
                            slot: 1,
                            flag: true
                        },
                        MacroSlotEntry {
                            slot: 2,
                            flag: false
                        }
                    ]
                }
            }
        );
        // Data form: slot = low 5 bits.
        let r = Reply::parse_assembled(0xA7, &[0x15, 1, 2, 3, 4, 5]).expect("parses");
        assert_eq!(
            r,
            Reply::MacroRead {
                form: MacroForm::Data {
                    slot: 0x15,
                    data: vec![1, 2, 3, 4, 5]
                }
            }
        );
    }

    #[test]
    fn op_ack_family() {
        for cmd in 0xB0..=0xB7 {
            let r = Reply::parse_assembled(cmd, &[0x01, 0x02]).expect("parses");
            assert_eq!(
                r,
                Reply::OpAck {
                    payload: vec![1, 2]
                }
            );
        }
    }

    #[test]
    fn acks_and_fallthrough() {
        assert_eq!(Reply::parse_assembled(0x1A, &[]), Ok(Reply::SlotReadAck));
        assert_eq!(Reply::parse_assembled(0x1E, &[]), Ok(Reply::LeaveAck));
        // Non-data codes fall through to the single-frame parser.
        assert_eq!(Reply::parse_assembled(0x91, &[]), Ok(Reply::PingAck));
        assert_eq!(
            Reply::parse_assembled(0x18, &[1]),
            Ok(Reply::Generic { request_cmd: 0x18 })
        );
    }
}
