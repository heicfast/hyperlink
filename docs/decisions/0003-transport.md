# ADR-0003: BLE stack choice

**Decision:** target `btleplug` as the cross-platform central, with a
WinRT (`windows` crate) fallback spike if pairing/GATT-cache gaps appear
on Windows. Traits live in `hl-transport` so the backend is swappable.

**Status (2026-12-16):** traits corrected to async (btleplug 0.13 is
fully async); `ble` feature implements scan/connect/link
(compile-verified on Windows CI; runtime verification needs hardware
rigs — HARDWARE_TEST_PLAN.md H-1). Evidence shows the devices need: notify CCCD
subscribe on `d7f010e2`, paced single-outstanding writes, write type
default on the command characteristic, and write-no-response on the OTA
characteristic (EV-B-02..07).
