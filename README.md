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
| `hl-protocol` (frame/checksum/wire codec, commands) | Implemented, vector-tested, property-tested |
| `hl-firmware` (OTA packets + state machine) | Implemented (sim-level); **not yet hardware-verified** |
| `hl-sim` deterministic device simulator | Implemented |
| `hl-mapping` profile schema + curve math | Implemented |
| Desktop app shell (Tauri 2 + React) | Scaffold, demo simulator session |
| Real BLE transport (Windows) | Not started (ADR-0003) |
| Virtual output backends | Not started (ADR-0004) |

Full detail: `docs/parity/PARITY_MATRIX.md`, `docs/status/PROGRESS.md`,
`docs/status/UNKNOWNS.md`.

## Development

```bash
rustup default stable          # Rust 1.100.1 verified
corepack enable && pnpm install
cargo test --workspace         # 62 tests
cargo clippy --workspace --all-targets -- -D warnings
pnpm -r build && pnpm -r test
```

Windows installer: CI builds it on every push to `main` (Actions tab,
"Windows installer" job → artifacts). Tag `v*` → draft release with
checksums.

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
