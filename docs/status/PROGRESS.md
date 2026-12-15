# Progress log

## 2026-12-15 — session 1

**Done**
- Downloaded + hashed reference artefact; recon: manifest, permissions,
  components (EV-A, EV-B, EV-G).
- Protocol analysis: GATT topology, frame format, checksum table
  (DEX-payload ground truth), wire obfuscation codec, command catalogue
  v1, OTA packet format + flow, cloud API contract, session lifecycle.
  All in spec/ with evidence IDs.
- Feature inventory → Parity Matrix v1 (47 rows).
- Implemented + tested (62 tests, clippy -D warnings clean):
  hl-protocol (codec, checksum, commands, vectors cross-checked against
  an independent Python implementation), hl-firmware (OTA packets +
  state machine, CRC-16/MODBUS standard check value verified),
  hl-sim (device simulator), hl-mapping (profile v1 + curve math),
  hl-store (atomic JSON persistence), hl-app-core (session), traits for
  transport/output/device. xtask cleanroom check. Fuzz targets
  scaffolded (cargo-fuzz; not yet run — needs nightly).
- Desktop shell: Tauri 2 scaffold (demo simulator commands) + React 19
  strict-TS UI (builds, tests, typecheck green).
- CI: Rust matrix (win+ubuntu), frontend job, Windows installer bundle
  job, release workflow with checksums, nightly audits, dependabot.
  All actions pinned by SHA.
- Docs: ADRs 0001–0006, threat model v0, legal (provenance, open
  questions), privacy, hardware test plan, design directions.

**Not done (honest)**
- No BLE transport backend yet (btleplug) — traits + ADR only.
- No hardware verification at all (no device in this environment).
- Fuzz campaigns not run (need nightly toolchain install).
- CI not yet observed running (repo push is the final step of this
  session — first run may surface issues to fix next session).
- ESLint config has a runtime error (flat-config ESM resolution);
  typecheck/test/build are the verified gates.

**Next session** → docs/status/TODO.md.
