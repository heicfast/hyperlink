# Hardware test plan (pending hardware)

Required before any "Hardware-verified" parity status.

## Rig
- Controllers: at least one `98:B6:ED:` family and one other family;
  firmware versions reported by device-info query.
- Radios: Intel AX210, Realtek USB dongle (2 adapters minimum).
- Windows 10 22H2 + Windows 11 (current), x64.

## Cases
- H-1 handshake: ping (0x91) → info (0x16) → model set (0x1D) → mode
  read (0x97); assert seq echo, length byte = payload+5, checksum
  acceptance, alternating seq bit enforcement (PROTO-0002 OQ1/OQ2).
- H-2 wire codec: capture HCI snoop of a settings change; confirm
  pad-half selection and 16-byte plain-form limit on device replies.
- H-3 OTA: full update on sacrificial unit; END-frame chunk-count
  semantics (last index?) (PROTO-0006 OQ3); verify read-back cadence;
  interruption matrix (power loss at each state).
- H-4 mapping upload: validate a 2-control CK layout against
  PROTO-0007's bit-packing before shipping upload code.

## Log
Empty — no hardware available in session 1.
