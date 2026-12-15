# Spec: PROTO-0005 — Session lifecycle

- **Status:** DRAFT
- **Evidence:** EV-B-01, EV-B-04, EV-B-08, EV-C-02, EV-C-03

## Summary

Connection = GATT connect → service discovery → notify subscription →
readiness ack (0x21/0x23) → capability/model exchange (0x91 ping, 0x16 info
query, 0x1D model set, 0x97 mode read) → interactive session.

## State machine (app side, as evidenced)

```
        scan ──► connect ──► services ──► subscribe ──► ready(0x23)
                                                      │
        ┌─────────────────────────────────────────────┘
        ▼
   capability exchange: 0x91 ping → 0x16 info → 0x1D(model) → 0x97(mode)
        │
        ▼
   OPERATIONAL ──(settings/mapping/OTA traffic)──► …
        │
   link loss (state=DISCONNECTED)
        ▼
   reconnect policy (see below)
```

## Command pacing

- One outstanding request at a time; the next write is issued only after
  the device answers (notification with matching seq or write-ack) (EV-B-04).
- A periodic keepalive tick (20 ms in the reference app's handler loop)
  drains the queue; queue entries may carry per-entry delays.
- Firmware update takes exclusive ownership of the link: the reference
  stops the periodic writer and drives the OTA service directly (EV-B-04).

## Reconnect policy (evidence EV-B-08)

- On link loss, `98:B6:ED:` devices reconnect automatically up to 3 times
  (50 ms apart); other devices rely on user action or the foreground
  service's 2 s delayed retry when ACL reconnects.
- The GATT cache is refreshed (Android `refresh()` reflection) between
  attempts; the Windows equivalent is dropping cached services and
  re-discovering (our design).
- Saved device address in persistent storage drives auto-connect on app
  start and on ACL_CONNECTED broadcasts (mobile-only; desktop equivalent:
  reconnect to last device when adapter state changes).

## Model/capability negotiation (evidence EV-C-03, EV-C-06)

1. `0x91` ping (5-byte frame).
2. `0x16` device info → response reports storage model byte, device type
   (8/9 observed), model id, and for length ≥ 12: cast capability flags,
   cast X/Y ratios (byte 8 bit 0 = castType; bytes 9,10 = ratios).
3. `0x1D` model set (with seq byte forced to 255) and mode read `0x97`.
4. New-firmware detection: `is_new_2_ver` flags branch behaviour across
   the whole app (2 = "host" product family) — our model must keep these
   capability bits (see hl-device).

## Desktop design decisions (ours, not vendor)

- Session actor owns the link exclusively; UI never issues raw writes.
- All requests carry timeouts (default 2 s, configurable) and typed errors:
  `Recoverable | UserActionRequired | DeviceFault | ProtocolViolation | Fatal`.
- Telemetry (button-state frames 0x1F) is routed to a bounded broadcast
  channel; slow consumers drop, never block the session.

## Open questions

1. Does the device require the 0x1D model-set before any settings traffic,
   or only for storage switching? (H-1.)
2. Timeouts/retries the device itself enforces (none evidenced).

## Risks

- Missed ordering constraints (ping-before-info-before-model) would look
  fine against the simulator but wedge real firmware; ordered integration
   test with `hl-sim` plus hardware test H-1 covers this.
