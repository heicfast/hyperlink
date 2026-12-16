//! Device profile from the handshake reply (request `0x91`).
//!
//! Evidence: reference `b1.S0` (jadx `com/pulsenet/inputset/util/b1.java`,
//! the reply handler for code 145 = `0x91`): the reply cache carries
//! `vidH vidL pidH pidL verMaj verMin [flags]` where
//! - `vid` is the two id bytes as padded lowercase hex (`w0.b(toHexString(b), 2)`)
//! - `pid` likewise
//! - `device_id` = top 4 bits of the 16-bit pid (`w0.i(pid, 16).substring(0,4)`)
//! - display version = `toHexString(verMaj)` + `"."` + padded `toHexString(verMin)`
//!   (e.g. `1.03`)
//! - the OTA query's `version` param = 4-digit padded form (`0103`)
//! - the optional flags byte: bits 7-5 = device class (2 selects the
//!   "new gen 2" endpoint family), bit 3 = sensor, bits 3-0 = model;
//!   class 2 with model 0/7/8 → `is_new_2_ver` 1, class 2 otherwise → 2
//!   (evidence `S0`), other classes → the class itself.
//!
//! Verified live 2026-12-16: the OTA catalogue keys on these exact
//! `vid`/`pid` hex strings, and the query's `version` in the `0103`
//! form is what the reference sends (`v.java:120` passes
//! `DeviceBean.getOriginalVersion()`).

/// The device identity block delivered by the `0x91` handshake reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceProfile {
    /// Vendor id, 4 lowercase hex characters (e.g. `"1001"`).
    pub vid: String,
    /// Product id, 4 lowercase hex characters (e.g. `"2001"`).
    pub pid: String,
    /// Device id: the top 4 bits of the 16-bit pid.
    pub device_id: u8,
    /// Display firmware version (e.g. `"1.03"`).
    pub version: String,
    /// The OTA query form of the version (`"0103"`).
    pub original_version: String,
    /// Model code (low 4 bits of the flags byte), if present.
    pub model: Option<u8>,
    /// Sensor flag (bit 3 of the flags byte), if present.
    pub sensor: Option<u8>,
    /// Device class (top 3 bits of the flags byte), if present.
    pub device_class: Option<u8>,
    /// Endpoint-family selector (`is_new_2_ver`): 2 selects the
    /// changeKey (`…_kbs`) cloud family.
    pub is_new_2_ver: u8,
    /// The raw reply bytes.
    pub raw: Vec<u8>,
}

/// Padded (2-char) lowercase hex of one byte — the reference's
/// `w0.b(Integer.toHexString(b), 2)`.
fn hex2(b: u8) -> String {
    format!("{b:02x}")
}

impl DeviceProfile {
    /// Parse the `0x91` reply cache (`S0`). Returns `None` for payloads
    /// shorter than the six identity bytes (a bare ack carries none).
    #[must_use]
    pub fn parse(cache: &[u8]) -> Option<Self> {
        // Six identity bytes; an optional seventh carries the flags.
        let [vh, vl, ph, pl, maj, min, rest @ ..] = cache else {
            return None;
        };
        let vid = format!("{}{}", hex2(*vh), hex2(*vl));
        let pid = format!("{}{}", hex2(*ph), hex2(*pl));
        let device_id = u8::try_from(((u16::from(*ph) << 8) | u16::from(*pl)) >> 12).unwrap_or(0);
        // Reference: unpadded major + "." + padded minor.
        let version = format!("{maj:x}.{min:02x}");
        let original_version = format!("{}{}", hex2(*maj), hex2(*min));
        let (model, sensor, device_class, is_new_2_ver) = match rest.first() {
            Some(&flags) => {
                // String-indexed bits of `w0.a(flags)` (MSB-first):
                // class = chars 0-2 (bits 7-5), sensor = char 3
                // (bit 4), model = chars 4-7 (bits 3-0).
                let class = flags >> 5;
                let sensor = (flags >> 4) & 1;
                let model = flags & 0x0F;
                let n2v = if class == 2 {
                    if model == 0 || model == 7 || model == 8 {
                        1
                    } else {
                        2
                    }
                } else {
                    class
                };
                (Some(model), Some(sensor), Some(class), n2v)
            }
            None => (None, None, None, 0),
        };
        Some(Self {
            vid,
            pid,
            device_id,
            version,
            original_version,
            model,
            sensor,
            device_class,
            is_new_2_ver,
            raw: cache.to_vec(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_reference_shape() {
        // vid 1001, pid 2001, fw 1.03, class 2 / sensor 1 / model 7.
        let p = DeviceProfile::parse(&[0x10, 0x01, 0x20, 0x01, 0x01, 0x03, 0x57])
            .expect("profile parses");
        assert_eq!(p.vid, "1001");
        assert_eq!(p.pid, "2001");
        assert_eq!(p.version, "1.03");
        assert_eq!(p.original_version, "0103");
        assert_eq!(p.device_id, 2, "top 4 bits of 0x2001");
        assert_eq!(p.model, Some(7));
        assert_eq!(p.sensor, Some(1));
        assert_eq!(p.device_class, Some(2));
        // Class 2, model 7 → is_new_2_ver 1 (S0 rule).
        assert_eq!(p.is_new_2_ver, 1);
    }

    #[test]
    fn six_byte_form_has_no_flags() {
        let p = DeviceProfile::parse(&[0x10, 0x01, 0x10, 0x01, 0x01, 0x00]).expect("parses");
        assert_eq!(p.version, "1.00");
        assert_eq!(p.original_version, "0100");
        assert_eq!(p.model, None);
        assert_eq!(p.is_new_2_ver, 0);
        assert_eq!(p.device_id, 1);
    }

    #[test]
    fn short_payload_is_not_a_profile() {
        assert!(DeviceProfile::parse(&[]).is_none());
        assert!(DeviceProfile::parse(&[0x10, 0x01, 0x10]).is_none());
    }

    #[test]
    fn class_two_with_other_models_selects_kbs_family() {
        // class 2, model 1 → is_new_2_ver 2 (the changeKey family).
        let p = DeviceProfile::parse(&[0x10, 0x01, 0x20, 0x01, 0x01, 0x02, 0x42]).expect("parses");
        assert_eq!(p.is_new_2_ver, 2);
        assert_eq!(p.model, Some(2));
    }
}
