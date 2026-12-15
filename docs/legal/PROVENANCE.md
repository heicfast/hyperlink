# Provenance log

- 2026-12-15, session 1: downloaded `port.zip` (SHA-256
  `44e70c3d…d34c93`), extracted APK + tree **outside this repo**.
- Analysis produced `evidence/01-recon-report.md` and `spec/PROTO-000x`
  documents. All byte-level facts (UUIDs, opcodes, tables, CRC
  parameters) are interoperability facts permitted under the clean-room
  rules (§2.2); they are cited by evidence ID in specs and tests.
- `hl-protocol` tables were generated from DEX `fill-array-data`
  payloads (script kept outside the repo, per §2.5) and committed as
  data with evidence comments — no vendor code, identifiers, strings or
  assets are copied.
- `xtask cleanroom` gates future commits against a vendor-string
  deny-list (currently empty pending hash-generator, T-17).
