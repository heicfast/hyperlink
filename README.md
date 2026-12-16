# Hyperlink

**A desktop companion app for controllers that speak the KeyLinker
protocol.** Clean-room re-implementation in Rust (core) + Tauri 2 +
React + TypeScript. Primary target: Windows 10/11 x64.

> **Built on the KeyLinker Protocol.**
>
> Hyperlink is an independent project and is not affiliated with,
> endorsed by, or sponsored by ShenZhen ZhiXu Technology Co., Ltd.
> KeyLinker is a trademark of its respective owner.

## Status

| Layer | State |
|---|---|
| `hl-protocol` (frame/checksum/wire codec, 100+ commands/replies) | Complete, golden-vector verified |
| `hl-mapping` (CK layouts, macros, curves, skins) | Complete wire record formats |
| `hl-app-core` (load orchestration + full upload orchestration) | Complete — the `b1.f1` port, end-to-end ack-tested |
| `hl-firmware` (the `s1` DFU protocol) | Protocol port complete; **not yet hardware-verified** |
| `hl-cloud` (vendor cloud API, OTA + share) | Live-verified against the vendor service — all 12 endpoints incl. real request bodies, AES share-zip decrypt, OTA catalogue census (7 entries) |
| `hl-sim` deterministic device simulator | Complete |
| `hl-store`/`hl-output`/`hl-device`/`hl-transport` | Implemented |
| Desktop app (Tauri 2 + React) | Editor + settings + OTA + app-release + cloud-layout-browser panels, device-profile readout, simulator session |
| Real BLE transport (Windows) | Implemented (btleplug central; ships in every release build — v1.0.0 shipped without it by mistake, `ble` is now default) |
| Release quality gates | `windows-smoke` CI: every tagged build is installed + launched on a real Windows runner and must mount its frontend; `xtask wiring` gate: every UI invoke ↔ registered command, every control wired |
| Virtual output backends | Scaffolded (ADR-0004) |

Full detail: `docs/parity/PARITY_MATRIX.md`, `docs/status/PROGRESS.md`,
`docs/status/UNKNOWNS.md`.

## Development

```bash
rustup default stable          # Rust 1.100.1 verified
corepack enable && pnpm install
cargo test --workspace         # 177 tests
cargo clippy --workspace --all-targets -- -D warnings
pnpm -r build && pnpm -r test
```

Windows installer: CI builds it on every push to `main` (Actions tab,
"Windows installer" job → artifacts). Tag `v*` → draft release with
checksums + the Windows smoke workflow installs and launches the build
on a real runner (fails unless the frontend mounts).

## Clean-room discipline

The reference application was analysed to extract interoperability
facts (UUIDs, opcodes, frame layouts, checksum tables) under a strict
protocol: `spec/` documents the facts, `evidence/` records how each was
observed, and production code cites specs — never the reference
implementation. The reference artefact is **not** redistributed here;
vendor firmware images are never bundled (`docs/legal/`). `cargo run -p
xtask -- cleanroom` scans the tree for vendor-derived strings.

## License

MIT OR Apache-2.0 (default; owner decision tracked in ADR-0001).
