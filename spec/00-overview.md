# Spec: OVERVIEW — KeyLinker protocol as evidenced

- **Status:** DRAFT (review pending; implementation proceeds from the REVIEWED
  sub-specs PROTO-0002, PROTO-0003, PROTO-0006, which carry verified test
  vectors)
- **Analyst:** Protocol analysis session 1 (2026-12-15)
- **Evidence:** EV-A-01 … EV-A-99 (see `evidence/01-recon-report.md`)

## What the reference product is

The reference Android application ("the reference app", package
`com.pulsenet.inputset`, versionName 3.75, versionCode 375) is a companion
app for gamepads that implement the vendor's device firmware. It connects
over Bluetooth Low Energy, reads and writes hardware settings (joystick
ranges and curves, trigger ranges, motors, lighting, NFC, equalizer,
shutdown timers), edits on-device stored button layouts ("storages"),
uploads macro/sequence data, performs firmware updates ("OTA"), and shares
configuration packs via a cloud service. A second product line ("host"/
"Joypad", plus "CK" custom-key editors) exposes the same machinery with a
different editor surface.

This repository re-implements the *protocol and capability set* on the
desktop, from this written specification, under clean-room rules
(see `docs/legal/PROVENANCE.md`).

## Transport family (evidence: EV-B-01, EV-B-02, EV-B-03)

1. **BLE GATT** — the only evidenced transport. One custom service with a
   write characteristic (app→device) and a notify characteristic
   (device→app); a second custom service used exclusively during firmware
   update. Details: PROTO-0001.
2. **Network (HTTPS)** — firmware catalogue, app-update check, cloud
   share/upload of configuration packs, macro game list. Details:
   PROTO-0008. Not telemetry; the reference app contains no analytics SDK
   for this domain.
3. **No USB, no classic SPP data channel, no Wi-Fi data channel** are
   evidenced by permissions or code (EV-A-03: no USB host permission; the
   two `00010203-…` UUIDs are used as GATT service/characteristic IDs, not
   RFCOMM SPP).

## Layering (evidence: EV-B-04, EV-C-01)

```
┌────────────────────────────────────────────┐
│ Feature layer (settings, mapping, OTA)     │  command builders (PROTO-0004)
├────────────────────────────────────────────┤
│ Frame layer                                │  [cmd][len][seq][rand][payload][ck]  (PROTO-0002)
├────────────────────────────────────────────┤
│ Wire codec (obfuscation)                    │  byte shuffling + XOR pads        (PROTO-0003)
├────────────────────────────────────────────┤
│ GATT write/notify on the custom service    │  (PROTO-0001)
└────────────────────────────────────────────┘
```

The device sends notifications in the same frame + wire format; responses
are correlated by the echoed sequence byte (frame byte 2), not by a response
command ID (EV-C-02).

## Spec index

| ID | Topic | Status |
|---|---|---|
| PROTO-0001 | Transports & GATT topology | DRAFT |
| PROTO-0002 | Frame format & checksum | REVIEWED (vector-verified) |
| PROTO-0003 | Wire obfuscation codec | REVIEWED (vector-verified) |
| PROTO-0004 | Command catalogue | DRAFT (IDs evidenced; semantics partial) |
| PROTO-0005 | Session lifecycle | DRAFT |
| PROTO-0006 | Firmware update ("OTA") | REVIEWED (format verified; on-device flow untested) |
| PROTO-0007 | Mapping/profile upload format | DRAFT (bit-packing evidenced, semantics partial) |
| PROTO-0008 | Cloud HTTP API | DRAFT |

## Non-goals

- Reproducing the reference app's UI, strings, icons, or assets.
- Reproducing mobile-only surfaces that have no desktop meaning (touch
  overlay rendering); these map to desktop equivalents per
  `docs/parity/PARITY_MATRIX.md`.
- Reproducing any mobile-specific OEM workarounds (Android brand quirks are
  recorded as evidence EV-C-06 but do not apply to Windows).
