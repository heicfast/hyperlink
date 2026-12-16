//! Cross-check of the command catalog against golden vectors generated
//! by the independent Python re-derivation of the reference builders
//! (`scripts/gen_catalog_vectors.py`, analysis side). Zero-hallucination:
//! expected frames come from the JSON, never from the Rust builders.

#![allow(clippy::indexing_slicing)]

use hl_protocol::command::{Command, ExtCommand};
use hl_protocol::ext_header::ExtSeqState;
use hl_protocol::frame::Frame;
use hl_protocol::seq::SeqState;

#[derive(serde::Deserialize)]
#[allow(dead_code)]
struct Vector {
    #[serde(skip)]
    builder: String,
    cmd: u8,
    #[serde(rename = "byte1")]
    _byte1: u8,
    #[serde(rename = "byte2")]
    _byte2: u8,
    #[serde(skip)]
    nonce: u8,
    #[serde(skip)]
    payload: Vec<u8>,
    frame: Vec<u8>,
}

#[derive(serde::Deserialize)]
struct Vectors {
    vectors: Vec<Vector>,
}

#[test]
fn extended_frames_match_reference_vectors() {
    let raw = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/ext_vectors.json"
    ))
    .expect("vectors file exists");
    let vs: Vectors = serde_json::from_str(&raw).expect("valid json");

    let mut seq = ExtSeqState::new();
    // Replay in generation order: the shared counter position determines
    // byte 2 exactly as in the Python model.
    let bulk = ExtCommand::Bulk {
        cmd: 0x18,
        id: 0b101_100,
        data: vec![0x11, 0x22, 0x33, 0x44],
    }
    .build(&mut seq, 0x37)
    .expect("builds");
    assert_eq!(bulk, vs.vectors[0].frame, "V");

    let x = ExtCommand::Bulk {
        cmd: 0x25,
        id: 0b101_100,
        data: vec![0x11, 0x22, 0x33, 0x44],
    }
    .build(&mut seq, 0x42)
    .expect("builds");
    assert_eq!(x, vs.vectors[1].frame, "X");

    let i0 = ExtCommand::Bulk {
        cmd: 0x1A,
        id: 0b101_100,
        data: vec![0x11, 0x22, 0x33, 0x44],
    }
    .build(&mut seq, 0x09)
    .expect("builds");
    assert_eq!(i0, vs.vectors[2].frame, "i0");

    let k0 = ExtCommand::Chunk {
        cmd: 0x36,
        id: 0b1100,
        data: vec![0x11, 0x22, 0x33, 0x44],
    }
    .build(&mut seq, 0x5A)
    .expect("builds");
    assert_eq!(k0, vs.vectors[3].frame, "k0");

    let m0 = ExtCommand::ChunkRot {
        id: 0b101_100,
        i6: 5,
        data: vec![0x11, 0x22, 0x33, 0x44],
    }
    .build(&mut seq, 0x77)
    .expect("builds");
    assert_eq!(m0, vs.vectors[4].frame, "m0");

    let w = ExtCommand::KeyData13 {
        id: 0,
        data: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
    }
    .build(&mut seq, 0x01)
    .expect("builds");
    assert_eq!(w, vs.vectors[5].frame, "W");

    let s0 = ExtCommand::MacroSlot {
        slot: 3,
        macro_bytes: [0xA1, 0xA2, 0xA3, 0xA4, 0, 0, 0, 0],
    }
    .build(&mut seq, 0x33)
    .expect("builds");
    assert_eq!(s0, vs.vectors[6].frame, "s0");
}

#[test]
fn plain_forms_match_reference_vectors() {
    let raw = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/ext_vectors.json"
    ))
    .expect("vectors file exists");
    let vs: Vectors = serde_json::from_str(&raw).expect("valid json");

    // a0: plain form, K() seq 1, nonce 0x2B.
    let mut k = SeqState::new();
    let a0 = Command::CastCalibration {
        packed: [7, 5, 0x61, 0x84, 0x33, 0, 0, 0],
    }
    .build(&mut k, 0x2B);
    assert_eq!(a0.to_bytes(), vs.vectors[7].frame, "a0");

    // N: plain form cmd 0x1E (fresh K() counter, matching the vector).
    let mut k2 = SeqState::new();
    let n = Command::Leave.build(&mut k2, 0x19);
    assert_eq!(n.to_bytes(), vs.vectors[8].frame, "N");
    assert_eq!(
        Frame::parse(&vs.vectors[8].frame).expect("parses").cmd,
        0x1E
    );
}
