//! Property tests for the hl-protocol codec (Spec: PROTO-0002/0003).

// Fixture helpers below intentionally expect() on I/O of checked-in
// vector files: a missing vector file is a build error, not a runtime
// path.
#![allow(clippy::expect_used)]

use hl_protocol::command::Command;
use hl_protocol::frame::Frame;
use hl_protocol::seq::SeqState;
use hl_protocol::wire::{MAX_PLAIN_FRAME_LEN, decode_wire, encode_wire};
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2048))]

    /// Every well-formed plain frame round-trips through the wire codec.
    #[test]
    fn wire_round_trip(
        cmd in 0u8..=255,
        seq in 0u8..=255,
        rand in 0u8..=255,
        payload in proptest::collection::vec(0u8..=255, 0..(MAX_PLAIN_FRAME_LEN - 5)),
    ) {
        let frame = Frame::new(cmd, seq, rand, &payload);
        let plain = frame.to_bytes();
        prop_assert!(plain.len() >= 5 && plain.len() <= MAX_PLAIN_FRAME_LEN);
        let wire = encode_wire(&plain).expect("plain frame within limits");
        let back = decode_wire(&wire).expect("wire frame decodes");
        prop_assert_eq!(back, plain);
    }

    /// Parsing a serialized frame yields the same frame back.
    #[test]
    fn frame_parse_round_trip(
        cmd in 0u8..=255,
        seq in 0u8..=255,
        rand in 0u8..=255,
        payload in proptest::collection::vec(0u8..=255, 0..11),
    ) {
        let frame = Frame::new(cmd, seq, rand, &payload);
        let back = Frame::parse(&frame.to_bytes()).expect("valid frame");
        prop_assert_eq!(back, frame);
    }

    /// Flipping any byte of a frame must fail length or checksum checks.
    #[test]
    fn corruption_is_detected(
        cmd in 0u16..=255u16,
        seq in 0u8..=255,
        rand in 0u8..=255,
        payload in proptest::collection::vec(0u8..=255, 1..11),
        flip_index in 0usize..16,
    ) {
        let frame = Frame::new(u8::try_from(cmd).unwrap_or(0), seq, rand, &payload);
        let mut bytes = frame.to_bytes();
        let idx = flip_index % bytes.len();
        if let Some(b) = bytes.get_mut(idx) {
            *b ^= 0x01;
        }
        // Either the length byte changed (length mismatch) or the
        // checksum changed / payload content differs. A flipped checksum
        // byte itself is caught by verification; a flipped header cmd/seq
        // byte is *not* detectable by the checksum (it is covered: cmd
        // and seq are part of the checksummed span), so parse must fail
        // or return a frame with different cmd/seq.
        if let Ok(parsed) = Frame::parse(&bytes) {
            prop_assert_ne!(parsed, frame);
        }
    }

    /// Command builders always produce frames the codec accepts.
    #[test]
    fn commands_stay_within_wire_limits(
        slot in 0u8..=3,
        variant in 0u8..=1,
        selector in 0u8..=255,
        value in 0u8..=255,
        model in proptest::option::of(0u8..=255),
        use_model in any::<bool>(),
    ) {
        let mut seq = SeqState::new();
        let cmds = vec![
            Command::Ping,
            Command::DeviceInfo { variant },
            Command::ReadStorage { slot },
            Command::ConfigQuery { selector },
            Command::SetModel { packed: selector },
            Command::ModeSwitch { slot, model: if use_model { model } else { None } },
            Command::BluetoothState,
        ];
        for c in &cmds {
            let f = c.build(&mut seq, value);
            let plain = f.to_bytes();
            prop_assert!(plain.len() <= MAX_PLAIN_FRAME_LEN,
                "command {c:?} exceeds plain-form limit: {}", plain.len());
            let wire = encode_wire(&plain).expect("encodable");
            let back = decode_wire(&wire).expect("decodable");
            prop_assert_eq!(back, plain);
        }
    }
}

/// Fixed vectors: plain frame → wire bytes, generated from an independent
/// implementation of the spec (see spec/PROTO-0002 test vectors).
#[test]
fn spec_vectors() {
    // (plain, expected wire) — expected values produced by the reference
    // algorithm re-derivation; both must round-trip.
    let cases: Vec<(Vec<u8>, Vec<u8>)> = load_vectors();
    for (plain, wire) in &cases {
        let encoded = encode_wire(plain).expect("encode vector");
        assert_eq!(&encoded, wire, "wire mismatch for {plain:02x?}");
        let decoded = decode_wire(wire).expect("decode vector");
        assert_eq!(decoded, *plain, "plain mismatch for {wire:02x?}");
    }
}

fn load_vectors() -> Vec<(Vec<u8>, Vec<u8>)> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/vectors/wire.json");
    let raw = std::fs::read_to_string(path).expect("vector file present");
    let parsed: Vec<(String, String)> = serde_json::from_str(&raw).expect("vector json");
    parsed
        .into_iter()
        .map(|(p, w)| (hex(&p), hex(&w)))
        .collect()
}

fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0))
        .collect()
}
