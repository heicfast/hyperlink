# Verified dependency versions

Generated 2026-12-15 — queries against crates.io index and npm registry.

## Toolchains
| Tool | Version | Verified via |
|---|---|---|
| rustc/cargo | 1.100.1 (2026-11-25) | `rustc --version` |
| node | 24.23.0 | `node --version` |
| pnpm | 12.29.0 | corepack (npm registry dist-tag) |
| jadx (analysis) | 1.5.7 | github releases API |
| androguard (analysis) | 4.1.4 | PyPI |

## Rust (from Cargo.lock, resolved via crates.io index at add time)
| Crate | Version |
|---|---|
| -- | bit-set |
| -- | bitflags |
| -- | borsh-derive |
| -- | bytes |
| -- | cfg_aliases |
| -- | core_detect |
| -- | equivalent |
| -- | fastrand |
| -- | futures-core |
| -- | futures-util |
| -- | hashbrown |
| -- | hl-device |
| -- | hl-mapping |
| -- | hl-protocol |
| -- | hl-store |
| -- | indexmap |
| -- | js-sys |
| -- | linux-raw-sys |
| -- | mio |
| -- | once_cell |
| -- | proc-macro-crate |
| -- | proptest |
| -- | quote |
| -- | rand |
| -- | rand_xorshift |
| -- | rustix |
| -- | rusty-fork |
| -- | serde_core |
| -- | serde_json |
| -- | socket2 |
| -- | tempfile |
| -- | thiserror-impl |
| -- | tokio-macros |
| -- | toml_edit |
| -- | unarray |
| -- | uuid |
| -- | wasi |
| -- | wasm-bindgen-macro |
| -- | wasm-bindgen-shared |
| -- | windows-sys |
| -- | xtask |
| 0.1.0 | -- |
| 0.1.4 | -- |
| 0.10.5 | -- |
| 0.11.1 | -- |
| 0.11.1+wasi-snapshot-preview1 | -- |
| 0.12.1 | -- |
| 0.17.2 | -- |
| 0.2.130 | -- |
| 0.2.2 | -- |
| 0.25.21+spec-1.1.0 | -- |
| 0.3.1 | -- |
| 0.3.107 | -- |
| 0.3.34 | -- |
| 0.5.0 | -- |
| 0.6.7 | -- |
| 0.61.2 | -- |
| 1.0.0 | -- |
| 1.0.157 | -- |
| 1.0.230 | -- |
| 1.0.3 | -- |
| 1.0.47 | -- |
| 1.1.6 | -- |
| 1.12.0 | -- |
| 1.12.2 | -- |
| 1.2.6 | -- |
| 1.21.4 | -- |
| 1.29.3 | -- |
| 1.9.0 | -- |
| 2.0.21 | -- |
| 2.13.2 | -- |
| 2.15.0 | -- |
| 2.5.0 | -- |
| 2.7.2 | -- |
| 3.27.0 | -- |
| 3.5.0 | -- |
| autocfg | 1.5.2 |
| bit-vec | 0.10.2 |
| borsh | 1.9.0 |
| bumpalo | 3.20.4 |
| cfg-if | 1.0.5 |
| chacha20 | 0.10.2 |
| cpufeatures | 0.3.2 |
| errno | 0.3.15 |
| fnv | 1.0.7 |
| futures-task | 0.3.34 |
| getrandom | 0.4.4 |
| hl-app-core | 0.1.0 |
| hl-firmware | 0.1.0 |
| hl-output | 0.1.0 |
| hl-sim | 0.1.0 |
| hl-transport | 0.1.0 |
| itoa | 1.0.19 |
| libc | 0.2.191 |
| memchr | 2.8.4 |
| num-traits | 0.2.19 |
| pin-project-lite | 0.2.19 |
| proc-macro2 | 1.0.107 |
| quick-error | 1.2.3 |
| r-efi | 7.2.0 |
| rand_core | 0.10.1 |
| regex-syntax | 0.8.12 |
| rustversion | 1.0.23 |
| serde | 1.0.230 |
| serde_derive | 1.0.230 |
| slab | 0.4.12 |
| syn | 3.0.10 |
| thiserror | 2.0.21 |
| tokio | 1.54.2 |
| toml_datetime | 1.1.3+spec-1.1.0 |
| toml_parser | 1.1.7+spec-1.1.0 |
| unicode-ident | 1.0.27 |
| wait-timeout | 0.2.1 |
| wasm-bindgen | 0.2.130 |
| wasm-bindgen-macro-support | 0.2.130 |
| windows-link | 0.2.1 |
| winnow | 1.0.5 |
| zmij | 1.0.23 |

## npm (from apps/desktop/ui/package.json via `pnpm add` dist-tags.latest)
| Package | Version |
|---|---|
| react | 19.3.1 |
| react-dom | ^19.3.1 |
| @eslint/js | ^10.0.1 |
| @testing-library/react | ^16.3.3 |
| @types/react | ^19.3.4 |
| @types/react-dom | ^19.3.0 |
| @vitejs/plugin-react | ^6.3.1 |
| eslint | ^10.17.0 |
| globals | ^17.15.0 |
| jsdom | ^31.3.0 |
| typescript | 6.0.3 (see EXCEPTIONS.md) |
| typescript-eslint | ^8.76.0 |
| vite | ^8.4.3 |
| vitest | ^5.1.2 |

## Added session 2 (2026-12-16)

| Package | Version | Verified via |
|---|---|---|
| btleplug (optional, `ble` feature) | 0.13.6 | crates.io max_stable + source-read API |
| async-trait | 0.1.x (lock: latest 0.1) | cargo add + lockfile |
| sha2 (xtask) | 0.11.3 | cargo add |
| @tauri-apps/api (ui) | 2.13.0 | pnpm dist-tags; aligned with tauri crate 2.13.1 |
| typescript (ui) | 6.0.3 | pnpm view (7.0.2 `latest` unsupported by typescript-eslint — see EXCEPTIONS.md) |

Note: btleplug 0.13 API verified by reading the installed crate source
(async traits) before writing the backend.
