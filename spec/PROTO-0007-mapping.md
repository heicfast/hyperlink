# Spec: PROTO-0007 — On-device mapping/profile upload format (draft)

- **Status:** DRAFT — bit-packing is evidenced; full field semantics still
  being decoded.
- **Evidence:** EV-C-07, EV-F-01

## Summary

The device stores up to 4 button-layout "storages" (slots, named
`Storage1(HOME+A)` … `Storage4(HOME+Y)` in the reference UI). A layout is a
list of touch controls (buttons, joysticks, view zones, macros, combos) the
device replays as screen touches. Layouts are uploaded as a sequence of
bulk frames (PROTO-0004 cmds 0x31–0x37 / 0x24–0x27 with the extended
headers of PROTO-0002).

## Evidenced block format (CK layout stream, cmd 0x35 / function m0)

- Stream = 15-byte cells: cell 0 is a header triplet
  `[block_len_total, block_count_hi, flags|block_count_lo]`, then 5-byte
  records:
  - Record = `[x_lo, x_hi, y_lo, y_hi, meta]` — hmm, see below; the
    reference packs three 8-bit values from a 24-bit bitfield per record
    plus a 16-bit coordinate pair scaled by 5 (all values divided by 5 in
    the device coordinate space).
- 24-bit bitfield per control (built MSB-first): per-control flags for
  composite controls (Key+Joy 13/14/15/16 marker groups, view buttons
  18/19 with 4-bit codes, 8-direction joystick codes), then split into
  three bytes.
- Blocks are grouped 15 ints per frame; the header cell of each frame
  carries the running block index (bit-coding per extended `I` headers).

### Macro records (cmd 0x27 / function s0, EV-F-01)

- 8 macro cells per frame: `[slot+192, m0..m7]` where each `mi` is a
  per-button macro data byte (evidence: `ButtonBean.getMacroData5()`).
- Macro step streams (cmds 0x31–0x34, 0x36, 0x37) use the `p()/I()` header
  form: byte 1 = `(seq%8)<<5 | (len+5)&0x1F`.

## Our format vs device format

Our desktop profile format (hl-mapping) is our own JSON schema; the
device-upload encoding is a codec concern (this spec). The mobile app
stores profiles via Java-serialized ArrayLists in SharedPreferences
(evidence EV-F-02) — not portable; we do not reproduce that storage.

## Open questions

1. Exact bit meaning of the 24-bit control bitfield per record (partial
   decode of composite controls done; rest needs more call-site analysis).
2. How macro step data (points, durations, intervals, jump/slide flags)
   maps into the 8×`mi` bytes (EV-F-01 shows the container, not content).
3. How the "cast mode" calibration frame (cmd 0x29) relates to the layout
   coordinate space.

## Risks

- This is the least-verified layer; do not ship upload code paths until
  vectors are validated on hardware (H-4).
