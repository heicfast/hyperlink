# Spec: PROTO-0001 — Transports & GATT topology

- **Status:** DRAFT
- **Evidence:** EV-B-01, EV-B-02, EV-B-03, EV-B-05, EV-B-06, EV-B-07

## Summary

The reference app talks to devices exclusively over Bluetooth Low Energy
GATT. Two custom services are used: a "command" service for all normal
traffic, and a separate "OTA" service used only while flashing firmware.

## Service/characteristic table

| Role | UUID | Properties (evidence) |
|---|---|---|
| Command service | `d7f010e0-660d-46e9-96c3-19c4148bdab5` | — |
| Command write (app→device) | `d7f010e1-660d-46e9-96c3-19c4148bdab5` | write (default write type; EV-B-05) |
| Command notify (device→app) | `d7f010e2-660d-46e9-96c3-19c4148bdab5` | notify; CCCD `00002902-0000-1000-8000-00805f9b34fb` (EV-B-06) |
| OTA service | `00010203-0405-0607-0809-0a0b0c0d1912` | — |
| OTA characteristic (both directions) | `00010203-0405-0607-0809-0a0b0c0d2b12` | write-without-response for data; read for flash verification (EV-B-07) |

## Connection procedure (as evidenced)

1. Scan; connect with `connectGatt(autoConnect=false, TRANSPORT_LE)` (EV-B-01).
2. On connect → `discoverServices()`; cancel discovery.
3. On services discovered: subscribe to notifications on `d7f010e2…` by
   writing `ENABLE_NOTIFICATION_VALUE` to its CCCD (EV-B-06).
4. The app then queues commands; writes are serialized through an
   in-process queue with one outstanding request at a time (EV-B-04).
5. Device notifications arrive on `d7f010e2…`; the app runs every buffer
   through the wire decoder before dispatch (PROTO-0003) and verifies the
   frame checksum (PROTO-0002) — mismatched frames are dropped silently.

## Device identification (evidence EV-B-08, EV-C-03)

- Devices are recognized by advertisement; MAC prefixes select behaviour:
  - `98:B6:ED:` — auto-reconnect loop after link loss (up to 3 attempts,
    50 ms apart), maintained in a parallel device list (EV-B-08).
  - `98:B6:EC:` — address is remapped before reconnect (public↔static
    random translation) and paired-state cleanup runs `removeBond` (EV-B-08).
  - `98:B6:E9:` — reconnect handled by the service layer.
- Device identity inside the protocol: a model byte inside query responses
  (`currentModel`, see PROTO-0004 cmd 0x1D subcommands) plus VID/PID strings
  surfaced by the device-info response (e.g. `vid=1001 pid=0001` devices and
  OEM-branded names are special-cased; EV-C-03).
- `AndroidManifest` requires `android.hardware.bluetooth_le` (EV-A-02).

## Windows implementation notes (our design, not vendor behaviour)

- Use BLE central APIs; filter scans by the two service UUIDs above and by
  name prefix where available.
- GATT caching: the reference app force-refreshes the Android GATT cache via
  reflection (`BluetoothGatt.refresh()`); on Windows, drop and re-fetch the
  services tree on repeated handshake failures instead.
- Writes must be paced: one write outstanding, next after
  `onCharacteristicWrite`/notification; unbounded flooding is a known way to
  wedge these firmwares (EV-B-04 evidence of explicit queueing).

## Open questions

1. Are BLE connection parameters (interval, latency, timeout) negotiated by
   the device? (Needs HCI trace — see docs/status/UNKNOWNS.md U-1.)
2. Does any product variant bond/pair at the OS level? Only `removeBond`
   cleanup is evidenced, no createBond.

## Risks

- Other firmware families may expose additional services; scan filtering by
  the command service UUID alone could hide devices that only speak the OTA
  service after a failed update.
