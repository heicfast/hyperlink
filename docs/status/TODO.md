# TODO (≥20 open items — the backlog never runs dry)

| ID | Task | Acceptance |
|---|---|---|
| T-01 | Watch first CI run end-to-end; fix any workflow breakage | all jobs green on main |
| T-02 | ✅ done (session 2): TS 6.0.3 pin, lint in CI | — |
| T-03 | 🔄 skeleton done (session 2): async traits + ble feature, compile-checked on Windows CI; runtime needs hardware |
| T-04 | ✅ done (session 2): session actor + tests | — |
| T-05 | ✅ core done (session 2): frame-log feed + UI panel; export/save pending |
| T-06 | ✅ done (session 2): hl-device::reconnect | — |
| T-07 | ✅ first campaigns clean (37M + 69M execs, 0 crashes); nightly cadence pending |
| T-08 | Mutation testing (cargo-mutants) on hl-protocol/hl-firmware | clean run |
| T-09 | Coverage ≥90% on hl-protocol/hl-firmware/hl-mapping | llvm-cov report in CI |
| T-10 | Settings UI pages (joystick/trigger/motor/lighting/NFC/EQ/other) | parity rows P-100..P-113 Implemented→Tested |
| T-11 | ✅ demo done (session 2): LED panel + bitmap command; real 0x1F semantics still U-6 |
| T-12 | CK layout editor canvas + upload codec (PROTO-0007) | vectors validated on hardware (H-4) |
| T-13 | Macro recorder/editor model | schema + round-trip tests |
| T-14 | Press-gun + turbo/sensor semantics | parity rows Tested |
| T-15 | OTA UX: preflight gates, progress, failure recovery guide | fault-injection suite green |
| T-16 | Cloud share (codes) client per PROTO-0008 | terms review done first (U-7) |
| T-17 | ✅ done (session 2): 384 fingerprints, SHA-256 matching | — |
| T-18 | Firmware catalogue client (vid/pid/version only) | privacy review sign-off |
| T-19 | Output backend research + v1 (SendInput) per ADR-0004 | anti-footgun tests (release-all) |
| T-20 | i18n completion (7 locales), RTL pass | externalized strings audit |
| T-21 | Storybook/Ladle for the component library | visual regression in CI |
| T-22 | Windows code-signing (Azure Trusted Signing) | signed release artefact |
| T-23 | SBOM (CycloneDX) + provenance attestation in release | release.yml green |
| T-24 | Hardware test rig per HARDWARE_TEST_PLAN.md | H-1..H-4 logged |

## Session-3 queue

| ID | Task | Acceptance |
|---|---|---|
| T-25 | Push with a fresh GitHub token; watch CI to green incl. bundle job | all jobs green, installer artifact exists |
| T-26 | First CI-guided fixes of the tauri crate compile | bundle job green |
| T-27 | T-08 mutation testing (cargo-mutants) on hl-protocol/hl-firmware | clean run, report committed |
| T-28 | T-09 coverage (cargo-llvm-cov) ≥90% on protocol/firmware/mapping | CI report |
| T-29 | Runtime BLE verification on Windows + hardware rig | H-1 subset passes |
| T-30 | Settings UI pages (P-100..P-113) | parity rows Implemented→Tested |
| T-31 | CK layout editor + upload codec (P-200s) | vectors validated (H-4) |
| T-32 | Firmware catalogue client behind privacy review (U-7) | docs/privacy sign-off |
| T-33 | OTA UX (preflight gates, progress, recovery guide) | fault-injection suite green |
| T-34 | i18n completion (7 locales) + RTL pass | externalized-strings audit |
| T-35 | Storybook/Ladle component library + visual regression | CI job |
| T-36 | Windows code signing (Azure Trusted Signing) | signed release artefact |
| T-37 | SBOM + provenance in release workflow | release.yml green |

## Session-3 updates

- T-25/T-26 ✅: pushed clean; CI green through fa98630/f9b498f with
  installer artifact; tauri first-ever compile passed.
- T-29 (runtime BLE on hardware): the app + transport are wired;
  still needs a physical rig.
- T-30 (settings UI): command catalog is now complete — the P-100
  rows can move to Implemented as the pages land.
- T-38 ✅ (session 4): full typed reply surface — 14 kinds (name,
  setting, button-map, layout/3D, turbo, slide-screen, macro header,
  op acks, config, slot/leave acks, ping, negotiation, chunk
  progress) + `ReplyAssembler` implementing the reference's
  multi-frame cache rules (`b1.j` normal/stream forms, `b1.o`
  completeness); command catalog renamed to evidenced semantics
  (0x90 NameQuery, 0x93 SettingQuery, 0xB0 EditorOp with mode byte,
  0xB1-0xB7 op family); sim answers every query with realistic
  normal/stream-form payloads; 119 tests green.
- T-39 dependabot PR triage (rust-cache bump currently red);
  T-40 CK layout editor: read-flow phases mapped (0x98 buttons →
  0x9A layouts/3D → 0xA5 turbo → 0xA6 slide-screen → 0xA7 macros,
  each opened by the 192 phase trigger) over the verified typed
  command/reply surface;
  T-41 macros/skins paths.
- T-40b ✅ (session 4): editor load orchestration — the phase chain
  (trigger 192 opens each phase: 0x98 count/batches stride 3 → 0x9A
  per-index 3D → 0xA5 stride 5 → 0xA6 per-index → 0xA7 header+slots)
  implemented in hl-app-core::editor over the typed replies; the sim
  generates device data with the REAL hl-mapping encoders (strongest
  round-trip guarantee).
- T-42 ✅ first cut (session 4): hl-cloud — real reqwest client,
  base URL https://gpcloud.smart-one.cn/, both endpoint families
  (changeKey/ZhiLian: get_share/get_data/delete/upload), GET
  firmware-version query with all 7 evidenced params, typed
  OTABean1-equivalent response, multipart layout-zip upload; ships
  default-off behind the `cloud` feature pending the U-7 terms
  review; remaining: the JSON request bodies of the share family
  (call-site analysis) and the remaining response beans.
