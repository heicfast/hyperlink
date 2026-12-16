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

## 2026-12-16 — session 3 (parity push)

**Security first**: the session-1 token leak was root-caused — a crashed
`git bundle create` wrote a core dump into the repo root whose memory
image contained the token (remote-URL config); `git add -A` committed
it. The new token lives outside the repo (credential helper reads it),
core dumps are disabled + ignored, history was scrubbed before pushing,
and GitHub's push protection accepted all pushes.

**Measured parity** (audit tool, mechanical extraction): request-command
parity moved 6% → **100%** (all 35 reference command bytes now typed
builders, byte-verified against an independent Python re-derivation of
the vendor's packing math). Reply parsers 56%. Feature surface 20%.
Cloud 0% (privacy-gated). Hardware 0%.

**Done**
- Full command catalog from `e.java`: simple commands incl. the OEM
  handshake variant table (vivo/OPPO quirk bytes), SendMode (0x97) vs
  ModeSwitch (0x17) split, slot reads 0x1A/0x25/0x26, calibration cast,
  BluetoothState, Leave/TestMode
- Extended-header encoding (three packing forms H/I, p/I, r/D from the
  vendor math) + 6 typed ExtCommand variants covering all 17 bulk/chunk
  builders
- Response parsing: model/storage negotiation (storage model,
  capability bit, cast type MSB, X/Y ratios — exactly `b1.e1` case 151),
  ping/setting acks, chunk-stream progress mapping
- Session actor correlates on request byte 2 (correct for extended
  frames) and surfaces typed replies
- Production posture: desktop app real-BLE-first (`ble` feature,
  shipping installer builds with it), demo simulator is an explicit
  labelled action; CI compiles the desktop crate with the feature
- Corrected my own earlier claims: no length quirk exists on the N/O
  frames (the vendor's 172 is an unsent template value)
- CI green on fa98630/f9b498f incl. the Windows installer artifact;
  two Dependabot action-bump PRs appeared (the rust-cache bump fails
  the cache-dependent jobs; user decision pending)

**Honest gaps to 100%**: reply parsers 4/9 missing; CK layout editor,
macros, skins, NFC, cloud — all spec'd but unimplemented; feature UIs
20%; zero hardware verification (the `Implemented` statuses are
typed + unit-verified only); coverage/mutation runs landed late this session (below).

## Session-3 QA numbers

- Coverage (cargo-llvm-cov, pure workspace): **89.5% lines / 89.4%
  regions**; lowest: command.rs catalog arms (now exercised by the
  completeness test), hl-store 85%.
- Mutation (cargo-mutants, hl-protocol, 254 mutants): **206 caught /
  44 missed / 4 unviable — 81% score**. Misses concentrate in the
  packing bit-math (ext_header 22, seq 12, frame 7): the golden vectors
  pin specific counter positions, so bit-level mutations at other
  positions survive. Follow-up: exhaustive counter-position vectors
  (0..16) for the extended header + K() seq (tracked as T-43).

## 2026-12-16 — session 8 (v1.0.0 crash post-mortem + OTA deep-dive + cloud census)

**User reports**: the v1.0.0 installer crashes on open; the app says
firmware v1.0.3 is the latest available — dig for missed OTA APIs.

**Crash root-caused and fixed (C-4)**: `spawn_drain` called bare
`tokio::spawn` on the main thread inside the Tauri setup closure —
panics before any window appears ("must be called from the context of
a Tokio 1.x runtime"). Regression test
(`hl-app-core/tests/startup_spawn_panic.rs`) proves the semantics;
fix = `tauri::async_runtime::spawn`. Also added: panic hook + file
logging (`{config}/logs/startup.log` + `panic.log` + temp-dir copy),
a `windows-smoke` CI workflow that installs and launches every
tagged build on a real Windows runner and requires the frontend to
mount, and an `xtask wiring` gate (every `invoke` ↔ registered
command; every button/select/input carries a handler — negative
tested).

**Second release defect (C-5)**: `release.yml` built without
`--features ble`, so the SHIPPED v1.0.0 had no real BLE backend
(Scan/Connect dead). `ble` is now a default feature + the release
workflow passes it explicitly.

**OTA deep-dive (the "v1.0.3" lead)**: the 0x91 handshake reply is the
device-profile block (`b1.S0`): vid/pid (padded hex pairs), version
`major.minor` (unpadded major + padded minor → `1.03`), the OTA query
form `0103`, and a flags byte (class/sensor/model → `is_new_2_ver`).
Implemented as `hl_protocol::DeviceProfile` + `Reply::Handshake`; the
sim replies with the catalogued JSMG profile (labelled demo). The
`app_version` endpoint (the missed API): `?t=android&version=<code>&lang`
→ latest Android app 3.73/373 (live-verified; iOS entry exists) —
ported as `app_update_check` + a releases panel.

**Cloud census**: the public `get_cloud_data` body
(`{is_public, vid?, pid?, vc?, phone_size?, phone_lang?}`) returns the
whole catalogue — 18,989 entries, 148 real (vid,pid) profiles,
firmware 1.00–1.26 in the wild. Scanning the OTA service across all
148 profiles found SEVEN catalogue entries (vid 1001 × pid
0001/0002/0003/0005/0009/1001/2001, fw 1.01–2.25) — the earlier
"JSMG-only" claim is corrected (FW-2); only the JSMG file survives
server-side (the rest 404 "File not found."). Shared-layout zips are
AES-encrypted with the fixed password `zhiXuKeylinker123` (C-2) and
contain `data.txt` (the layout JSON — `locations` = 20-byte 0x18
chunks, `Locations3D` = 13-byte 0x1A chunks) + background/icon PNGs;
`mdf` = zip MD5 (verified live). The Gson wire key is `Locations3D`
(the field name), fixing our earlier `_$3DLocations` guess.

**Implemented**: `hl-cloud` browse (real body) + share-code lookup +
macro-game list + download+md5 + AES unzip (`ShareBundle`), desktop
commands `read_device_profile` / `ota_check` (device-profile-driven) /
`app_update_check` / `browse_cloud_layouts` / `fetch_cloud_layout`
(with cached catalogue and background preview), OTA-panel profile
readout, cloud-layout browser panel, i18n (en/zh). U-11 closed.

**Numbers**: 177 tests green, clippy 0, cleanroom 384 fingerprints,
wiring gate ok, four UI gates green. Version 1.0.1.

**Honest gaps**: hardware verification still 0% (the smoke runner has
no Bluetooth adapter — it verifies startup, not BLE); the cloud
`delete_share` endpoint is typed but unexercised (no live test — it
would destroy data); applying a downloaded cloud layout to a device
(browse→apply) is RE'd but not yet wired (the chunks are stored frames;
`upload_flow` integration pending); the OTA panel shows catalogue
entries but the firmware files for six of the seven are gone
server-side (only JSMG 1.02 downloads).
