# Spec: PROTO-0003 — Wire obfuscation codec

- **Status:** REVIEWED (round-trip verified against the reference algorithm;
  tables from DEX ground truth)
- **Evidence:** EV-C-04, EV-D-01, EV-D-03

## Summary

Plain frames (PROTO-0002) never touch the GATT characteristic directly.
Both directions pass through a byte-shuffling + XOR-pad codec. Its
constants live in `hl-protocol/src/tables.rs`.

## Encode (app → device), function `h`

Given plain frame `P` of length `n` and output `W`:

```
W[0] = P[0] ^ ((P[2] + P[3]) - 154)   # cmd  ^ f(seq, rand)
W[1] = P[1] ^ ((P[2] + P[3]) + 155)   # len
W[2] = (P[2] - 173) ^ P[3]            # seq
W[3] = (P[3] + 191) ^ 219             # rand
for i in 4 .. n-1:
    W[i] = P[i] ^ ((P[2] + P[3]) - PAYLOAD_PAD[i-4])
W[n-1] = P[n-1]                       # checksum copied unchanged (arith layer)
half = ((W[3] & 0x02) == 0x02) ? 20 : 0
for i in 0 .. n:
    W[i] ^= FRAME_PAD[half + i]
```

All arithmetic is mod 256 (u8 wrapping). `PAYLOAD_PAD` has 15 entries and
covers payload bytes 4..18; payload indices beyond 15 reuse
`PAYLOAD_PAD[i % 15]`? — **no**: the reference indexes the 15-entry table
directly (`PAYLOAD_PAD[i-4]`), so frames with payload length > 11 (byte
index > 15) read beyond the table. In the reference this is a Java array
bounds read of a *field* array — it would throw. Evidence: every built
command frame with long payloads uses the extended header forms where the
pad loop still indexes `PAYLOAD_PAD[i-4]` with `i` up to `n-2`; the
reference app therefore never sends plain-form frames longer than 16 bytes
(4 header + 11 payload + 1 ck = 16). **Our implementation must reject
plain-form frames longer than 16 bytes** (see Open question 3).

## Decode (device → app), function `g`

Given wire frame `W` of length `n`:

```
half = ((W[3] ^ FRAME_PAD[3]) & 0x02) != 0 ? 20 : 0
for i in 0 .. n:
    P[i] = W[i] ^ FRAME_PAD[half + i]
rand = (P[3] ^ 219) - 191            # recover rand byte
P[3] = rand
seq  = (P[2] ^ rand) + 173           # recover seq byte
P[2] = seq
P[1] = P[1] ^ ((seq + rand) + 155)
P[0] = P[0] ^ ((seq + rand) - 154)
for i in 4 .. n-1:
    P[i] = P[i] ^ ((seq + rand) - PAYLOAD_PAD[i-4])
```

The final `ck` byte (index n-1) is recovered by the same payload loop
(`i = n-1` uses `PAYLOAD_PAD[n-5]`), consistent with the encode side
applying the pad XOR to the whole array *after* the arithmetic layer.

## Constants

- `PAYLOAD_PAD` (15 bytes) and `FRAME_PAD` (40 bytes = two 20-byte halves)
  are in `hl-protocol/src/tables.rs`, extracted verbatim from the reference
  bytecode payloads (EV-D-01). The pad-half selection bit is bit 1 of the
  *encoded* byte 3, which equals bit 1 of `(rand + 191) ^ 219 ^ pad` — the
  decoder detects it from the wire byte itself, so the codec is
  self-synchronizing per frame.

## Round-trip property

For any plain frame `P` of length 5..=16: `decode(encode(P)) == P`.
For any wire frame `W`: `encode(decode(W)) == W` (both directions are
involutions given the same tables). Property-tested in
`crates/hl-protocol/tests/codec.rs` and fuzzed via `fuzz/fuzz_targets/`.

## Test vectors

In `crates/hl-protocol/tests/vectors/wire.json`: plain frame → wire bytes.
Each vector was produced by an independent implementation of this spec, then
cross-checked by round-trip.

## Open questions

1. Do *response* frames use the same pad-half logic? (Yes per the reference
   decode function, but no captured device frame confirms bit 1 ever
   selects the second half — hardware test H-2.)
2. Are there firmware versions without the codec (early "is_new_2_ver"
   branches suggest protocol revisions)? Track via UNKNOWNS U-4.
3. Confirm the 16-byte plain-form limit against a live device (H-2): does
   the device reject a 17-byte plain-form frame with bad table indexing or
   was the vendor table longer in RAM?

## Risks

- Off-by-one in the pad loop boundary (`i < n-1` vs `i <= n-1` on the
  encode side; the reference loop stops before the last byte in the
  arithmetic layer but the pad layer covers it) — covered by round-trip
  tests against reference-derived vectors.
