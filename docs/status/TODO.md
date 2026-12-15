# TODO (≥20 open items — the backlog never runs dry)

| ID | Task | Acceptance |
|---|---|---|
| T-01 | Watch first CI run end-to-end; fix any workflow breakage | all jobs green on main |
| T-02 | Fix ESLint flat-config ESM resolution in UI | `pnpm lint` exits 0 |
| T-03 | btleplug transport backend (scan/connect/subscribe) per PROTO-0001 | connects to real device, H-1 subset passes |
| T-04 | Session actor (tokio): queues, timeouts, typed errors | integration test with hl-sim |
| T-05 | Protocol inspector view (hex + parsed frames) | dev-only window, exportable traces |
| T-06 | Reconnect policy incl. MAC-prefix families (EV-B-08) | unit + sim tests |
| T-07 | Run fuzz campaigns (nightly) for both targets | 24h crash-free |
| T-08 | Mutation testing (cargo-mutants) on hl-protocol/hl-firmware | clean run |
| T-09 | Coverage ≥90% on hl-protocol/hl-firmware/hl-mapping | llvm-cov report in CI |
| T-10 | Settings UI pages (joystick/trigger/motor/lighting/NFC/EQ/other) | parity rows P-100..P-113 Implemented→Tested |
| T-11 | Key-test page (live button states from 0x1F frames) | sim-driven test |
| T-12 | CK layout editor canvas + upload codec (PROTO-0007) | vectors validated on hardware (H-4) |
| T-13 | Macro recorder/editor model | schema + round-trip tests |
| T-14 | Press-gun + turbo/sensor semantics | parity rows Tested |
| T-15 | OTA UX: preflight gates, progress, failure recovery guide | fault-injection suite green |
| T-16 | Cloud share (codes) client per PROTO-0008 | terms review done first (U-7) |
| T-17 | Deny-list hash generator for xtask cleanroom | CI-enforced |
| T-18 | Firmware catalogue client (vid/pid/version only) | privacy review sign-off |
| T-19 | Output backend research + v1 (SendInput) per ADR-0004 | anti-footgun tests (release-all) |
| T-20 | i18n completion (7 locales), RTL pass | externalized strings audit |
| T-21 | Storybook/Ladle for the component library | visual regression in CI |
| T-22 | Windows code-signing (Azure Trusted Signing) | signed release artefact |
| T-23 | SBOM (CycloneDX) + provenance attestation in release | release.yml green |
| T-24 | Hardware test rig per HARDWARE_TEST_PLAN.md | H-1..H-4 logged |
