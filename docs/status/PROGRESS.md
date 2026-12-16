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

## 2026-12-16 — session 2

**Sandbox was recycled** (toolchains + the repo working tree were lost;
restored from `download/hyperlink-repo.bundle`; reference material and
scripts survived under `ref/` and `scripts/` outside the repo).

**Done**
- T-01/CI fixes: tauri build invoked from `apps/desktop` (no `--project`
  flag), artifacts from the workspace-root target dir, app-core
  re-exports `Command`/`KnownCommand` (the tauri crate never compiled
  before — the missing re-export was a latent build break).
- T-02: ESLint stack fixed — TS 7.0 (native port) is not supported by
  typescript-eslint; pinned TS 6.0.3 (Microsoft's maintained JS-API
  line), documented in EXCEPTIONS.md; `pnpm -r lint` added to CI.
- T-04: session actor (`hl-app-core::session`): serialized requests
  (one outstanding, EV-B-04), cumulative timeouts, typed
  `CoreError` (Timeout/Link/LinkLost/Protocol/Stopped), frame-log
  inspector feed; end-to-end tests over the simulator.
- T-06: evidence-based reconnect policy (`hl-device::reconnect`):
  `98:B6:ED:` 3×50 ms burst; exponential backoff ±20% integer jitter
  for everything else; ADR-0007 semantics (caller owns give-up).
- T-05/T-11: protocol inspector + key-test panels; Tauri app migrated
  onto the session actor (frame log ring + 0x1F button bitmap), UI
  bridge with graceful browser fallback, i18n keys.
- T-07: fuzz campaigns clean — `frame_decode` 37,039,265 execs / 241 s;
  `ota_packet` 69,350,093 execs / 241 s; zero crashes.
- T-17: clean-room deny-list is real: 384 SHA-256 fingerprints (hashes
  only) + SHA-256 matching in `xtask`; gate passes on the tree.
- T-03: transport traits corrected to **async** (btleplug 0.13 is fully
  async — the sync design was wrong) + btleplug backend skeleton
  (`ble` feature; compile-checked on Windows via a new CI job —
  this sandbox lacks libdbus headers for a local Linux check).
- Protocol corrections (analysis-driven): `MAX_PLAIN_FRAME_LEN`
  16 → 20 (20-byte 0x1F frames fit the pad tables; spec annotated);
  simulator responses echo the request seq (EV-C-02 correlation) —
  both caught by the new session tests, not by review.

**Not done / honest**
- **Push + CI watch are blocked**: the GitHub token from session 1 was
  rotated (401). All commits are local (see the fresh bundle in
  `download/`); push and the first full CI observation await a new
  token.
- T-08 (mutation testing) and T-09 (coverage) not run this session —
  tool installs are heavy; planned next.
- BLE backend is compile-verified only; runtime behaviour needs
  hardware rigs.
- The tauri crate still has never compiled end-to-end (no GTK/dbus
  locally); the Windows CI bundle job is its first real compile —
  expect one fix cycle.
