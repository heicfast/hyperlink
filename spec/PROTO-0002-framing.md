# Spec: PROTO-0002 — Frame format & checksum

- **Status:** REVIEWED (round-trip and cross-verified against ground-truth
  bytecode payloads; see "Verification" below)
- **Evidence:** EV-C-01, EV-C-02, EV-C-05, EV-D-01, EV-D-02

## Summary

Every command and every notification (before/after the wire codec of
PROTO-0003) is a *frame*: a header of four bytes, a payload, and a trailing
table-driven checksum byte.

## Frame layout (plain form, i.e. after wire decode)

| Offset | Size | Field | Meaning |
|---|---|---|---|
| 0 | 1 | cmd | Command ID (see PROTO-0004) |
| 1 | 1 | len | Total frame length, including this byte's own header and the trailing checksum: `len = payload_len + 5` |
| 2 | 1 | seq | Sequence byte: monotonic counter with a toggle flag in bit 7 (see below) |
| 3 | 1 | rand | Random nonce byte, generated per frame |
| 4..n-2 | n-5 | payload | Command-specific |
| n-1 | 1 | ck | Checksum over bytes `0..n-2` (algorithm below) |

Minimum frame length is 5 (empty payload). The reference app drops frames
shorter than 3 bytes at the queue level (EV-C-01).

### Sequence byte (simple form, function `K`)

```
counter += 1
if counter % 2 == 0: seq = (counter % 128) + 128
else:               seq =  counter % 128
```

So bit 7 alternates every frame and the low 7 bits count 0..127. The
counter is per-connection state, reset to 0 on reconnect.

### Extended header forms

For bulk/macro transfers the reference app uses two alternative encodings
of bytes 1 and 2 (functions `H`, `I`, `p`, `r`, `D`):

- **Extended length byte** `H`: `0x80 | (model_bits << 5) | (len+5 & 0x1F)`
  — bit 7 set marks the extended form; two bits of the device model id are
  folded into the length byte.
- **Extended sequence byte** `I`: `(toggle << 7) | (model_bits << 3) |
  (counter % 8)` — the model bits replace the upper counter bits.
- **Sequence-length byte** `p`: `(counter % 8 << 3) | ((len+5) & 0x1F)` used
  as byte 1 with an `I`-style byte 2, for streamed macro blocks (cmds
  0x31–0x37, 0x25).

`model_bits` are derived from the negotiated device model byte (bits 2..7
of the model value; see PROTO-0004). Exact derivations are implemented in
`hl-protocol/src/seq.rs` and property-tested; treat any frame whose length
byte is inconsistent with its actual length as malformed.

## Checksum algorithm

A 256-entry substitution table `T` (bijective permutation of 0..=255,
extracted verbatim from the reference bytecode — see EV-D-01 for the method
and `hl-protocol/src/tables.rs` for the values):

```
state = 0
for byte in frame[0 .. len-1):
    state = T[state ^ byte]
ck = state
```

Verification: on receive, recompute over `frame[0..len-1]` and compare with
`frame[len-1]`; drop on mismatch (EV-C-02 — the reference dispatcher does
exactly this before parsing).

## Test vectors

Derived from the reference codec via round-trip (encode a frame, verify the
wire output decodes back and the checksum matches an independent
implementation of the algorithm above). Vector files:
`crates/hl-protocol/tests/vectors/*.json`.

| Vector | Frame (plain, hex) | Note |
|---|---|---|
| V-02-1 | `91 05 01 37 06` | Handshake ping (cmd 0x91, seq 1, rand 0x37), ck 0x06 |
| V-02-2 | `16 09 03 9c 03 df a9 01 e4` | Device-info query (cmd 0x16), ck 0xe4 |
| V-02-3 | `97 08 01 44 02 04 01 61` | Mode switch (cmd 0x97, storage slot 1), ck 0x61 |

(Vectors regenerate via `cargo test -p hl-protocol vectors` — the JSON also
carries the wire-encoded form covered by PROTO-0003.)

## Verification

1. Table extracted from the DEX `fill-array-data-payload` of the reference
   codec class (ground truth; decompiler symbolization is *not* trusted —
   see EV-D-01).
2. Permutation property validated (256 unique entries).
3. Reference builder functions reproduced in Rust; every vector's checksum
   recomputed independently matches.

## Error cases

- Length byte ≠ actual length → reject frame.
- Checksum mismatch → drop silently (no NACK on the wire; evidence EV-C-02).
- Seq byte of a response must equal the seq byte of the request it answers;
  unknown seq → ignore (EV-C-02: response dispatch looks up the pending
  request by seq).

## Open questions

1. Does the device enforce the alternating bit 7 of `seq`, or only equality
   with the request? (Hardware test H-1 in docs/qa/HARDWARE_TEST_PLAN.md.)
2. Is the `rand` byte required to differ per frame in the device's
   validation? (Hardware test H-1.)

## Risks

- The `len` semantics (`payload+5`) were derived from function `B` in the
   reference codec; an off-by-one would still pass round-trip tests but
   fail on device. Covered by hardware test H-1.
