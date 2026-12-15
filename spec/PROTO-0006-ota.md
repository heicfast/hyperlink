# Spec: PROTO-0006 — Firmware update ("OTA")

- **Status:** REVIEWED for packet/framing layer (verified against reference
  algorithm + tables); on-device flow untested without hardware.
- **Evidence:** EV-B-07, EV-E-01, EV-E-02, EV-E-03, EV-E-04

## Summary

Firmware images are transferred over the dedicated OTA GATT service
(`00010203-…-1912` / characteristic `…-2b12`) as a sequence of fixed
20-byte packets, each carrying a 16-byte image chunk plus chunk index and
CRC-16. The device periodically demands read-back verification. The image
itself is downloaded from the vendor catalogue (PROTO-0008) and MD5-checked
before flashing.

## Image source (evidence EV-E-04)

- Catalogue: `GET {base}g/admin/version?vid=&pid=&version=&ip=&mac=&time=&phone=`
- Response fields: `version`, `version_remark`, `md5` (field key `mdf`),
  `download_url`, `file_name`, `vid`, `pid`.
- The app verifies the download's MD5 against the catalogue value before
  starting the device transfer. **We additionally require TLS and reject
  hash mismatches; we never bundle images (see docs/legal/OPEN_QUESTIONS.md
  for the endpoint-terms question).**

## Packet format (evidence EV-E-01)

OTA uses a *different* framing from PROTO-0002/0003 — no wire codec, no
substitution checksum. Packets are fixed 20-byte writes:

| Offset | Size | Field |
|---|---|---|
| 0..2 | 2 | chunk index, little-endian |
| 2..2+n | ≤16 | image chunk (`n = 16` for all but the last chunk; `n = len % 16`, min 1, for the last; the remainder of the 18-byte data region is padded `0xFF` and *is* covered by the CRC) |
| 18..20 | 2 | CRC-16 over bytes `0..18`, little-endian |

- Total chunks: `ceil(image_len / 16)`; chunk `i` covers image bytes
  `16i .. 16i+16`.
- **CRC-16**: reflected (LSB-first), polynomial `0x8005` (reflected constant
  `0xA001`), init `0xFFFF`, no final xor — i.e. CRC-16/MODBUS parameters
  applied over the fixed 18-byte span (evidence EV-E-01: init constant
  `0xFFFF`, poly constant `-24575 & 0xFFFF = 0xA001`).

## Control frames (writes to the OTA characteristic, evidence EV-E-01)

| Frame (hex) | Meaning |
|---|---|
| `00 FF` | PREPARE — enter bootloader/OTA mode |
| `01 FF` | START — begin transfer (sent after PREPARE ack) |
| `02 FF cc cc~ 00 00 xx yy` | END — `cc` = chunk count LE16 (the index of the last chunk), `cc~` = bitwise complement of `cc` LE16, then two zero bytes, then CRC-16 LE16 over the first 6 bytes |

After each data packet's ack:

- Progress is reported as `floor((current_chunk+1)/total * 100)`.
- **Verification read-back**: every time `(chunk_count_so_far * 16) % 128
  == 0`, the app issues a GATT *read* of the OTA characteristic and
  compares the returned bytes against the packet data (fault → restart
  transfer). This is the device-side integrity handshake (EV-E-02).

## Transfer state machine (device side as evidenced; our engine implements
the mirrored client side as a typed state machine)

```
Idle → Preflight → EnterBootloader(PREPARE) → Start(START)
     → Transfer{chunk[i]} → (every 128 bytes: VerifyRead) → End(END frame)
     → RebootWait → PostVerify → Done
     |                ↘ Failed(recoverable: retry chunk; fatal: recovery guide)
```

Property tests in `crates/hl-firmware` assert: unreachable illegal
transitions, every fault-injection path (dropped ack, delayed ack, CRC
corruption, mid-transfer disconnect, wrong read-back) terminates in
`Failed` with a recovery action, never hangs.

## Preflight gates (our design, per project safety rules)

- Stable link (connected ≥ 5 s, no pending writes).
- Correct model: catalogue `vid`/`pid` must match the connected device's
  reported vid/pid (evidence: the reference matches them; EV-C-03).
- Image MD5 verified on disk before EnterBootloader.
- User confirmation dialog with explicit warning.
- Host sleep inhibited for the duration.

## Recovery

- If the device stays in bootloader (no response after END + reboot wait),
  guide the user through re-running PREPARE (the device remains in OTA
  mode and accepts a restart of the flow). Track in-app "stuck in
  bootloader" guidance page.
- Resume-after-interruption is **not** evidenced (chunk state is not
  persisted by the reference app); we restart from chunk 0 (documented
  decision, ADR-0007).

## Test vectors

`crates/hl-firmware/tests/vectors/ota.json`: sample image bytes → all
expected packets (index, data, CRC) for a full short image, including the
last-chunk padding and the END frame. Generated independently from this
spec, cross-checked against a re-implementation of the reference chunker.

## Open questions

1. Does the device ack data packets on the same characteristic (notify) or
   via write-acks only? (Evidence shows notify handling for OTA tags;
   H-3 hardware test.)
2. Exact meaning of the two zero bytes in the END frame.
3. Whether `cc` in END is last-index (total-1) — evidence says the last
   chunk index (EV-E-01 f455b semantics); H-3 confirms against a live
   update.

## Risks

- A wrong END-chunk-count interpretation bricks nothing (device verifies),
  but a wrong CRC parameter set corrupts chunks silently: covered by
  vector tests + first-run-on-hardware gate.
