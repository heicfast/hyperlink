# ADR-0004: desktop output backends

**Context:** mobile app maps to touches; desktop equivalents (project
§9): virtual gamepad, KBM injection, (optional) touch injection.
**Finding:** ViGEmBus has been announced retired/unmaintained; a signed
virtual-HID driver approach or SendInput-only v1 are the candidates.
**Decision:** v1 ships SendInput KBM only; gamepad output is a
researched follow-up (trait + safety contract already fixed in
`hl-output`). No driver dependency until the licensing/signing story is
settled.
