# Spec questions (implementer → analyst)

Implementers must not read reference material; route all questions here.

## Q1 (hl-protocol) — max plain-form frame length

PROTO-0003 caps plain-form frames at 16 bytes (payload-pad table is 15
entries). Should the *builder* reject longer payloads, or the codec?
**Answer (analyst):** the codec rejects plain-form input > 16 bytes with
`ProtocolViolation::PlainFrameTooLong`; builders must switch to extended
headers for larger payloads. (2026-12-15)

## Q2 (hl-firmware) — END chunk count semantics

Is the value in the END frame the total chunk count or the last index?
**Answer (analyst):** evidence shows the *last generated index*
(total − 1); see PROTO-0006 Open question 3 — implement as last-index,
flag with `Unverified` until hardware test H-3. (2026-12-15)

## Q3 (hl-transport) — do we need `btleplug` at all if only Windows matters?

Decision recorded in ADR-0003: yes, keep `btleplug` for cross-platform
central role, evaluate WinRT fallback if pairing/GATT gaps appear.
(2026-12-15)

## Q4 (hl-mapping) — profile schema for features with no desktop surface
(touch overlay rendering is mobile-only)?

Answer: keep the full data model (parity), render on desktop as an
interactive canvas editor; N/A-justifications live in the Parity Matrix.
(2026-12-15)
