# ADR-0003: BLE stack choice

**Decision:** target `btleplug` as the cross-platform central, with a
WinRT (`windows` crate) fallback spike if pairing/GATT-cache gaps appear
on Windows. Traits live in `hl-transport` so the backend is swappable.

**Status:** backend not yet implemented — spec PROTO-0001 and the trait
contract are in place. Evidence shows the devices need: notify CCCD
subscribe on `d7f010e2`, paced single-outstanding writes, write type
default on the command characteristic, and write-no-response on the OTA
characteristic (EV-B-02..07).
