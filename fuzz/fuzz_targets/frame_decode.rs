#![no_main]
//! Fuzz the wire codec + frame parser: arbitrary input must never panic,
//! and any bytes that decode must re-encode to the same wire form.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(plain) = hl_protocol::decode_wire(data) {
        if let Ok(wire) = hl_protocol::encode_wire(&plain) {
            assert_eq!(wire, data);
        }
    }
    let _ = hl_protocol::Frame::parse(data);
});
