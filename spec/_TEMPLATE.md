# Spec: <ID> — <Title>

- **Status:** DRAFT | REVIEWED
- **Analyst:** <name>
- **Reviewer:** <name> (must differ from analyst)
- **Updated:** YYYY-MM-DD
- **Evidence:** EV-xx, EV-yy (see `evidence/`)

## Summary

One paragraph: what this protocol element does, in our own words.

## Interoperability facts

Byte layouts, UUIDs, opcodes, algorithms, timing constraints — everything a
third party needs to interoperate. Present as tables, not prose.

| Field | Offset | Size | Meaning |
|---|---|---|---|

## State machine (if applicable)

```
States, transitions, triggers, error exits.
```

## Error cases

What the device/link does on malformed input, timeouts, illegal sequences.

## Test vectors

Captured-or-derived input bytes → parsed meaning. Derived vectors must state
how they were derived.

## Open questions

Numbered list; each maps to an entry in `docs/status/UNKNOWNS.md`.

## Risks

What we may have wrong and how a hardware test would detect it.
