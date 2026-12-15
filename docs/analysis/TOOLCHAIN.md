# Analysis toolchain (session 1)

| Tool | Version | Source | Purpose |
|---|---|---|---|
| Rust | 1.100.1 (2026-11-25) | rustup | implementation |
| jadx | 1.5.7 | github.com/skylot/jadx | decompile DEX |
| androguard | 4.1.4 | PyPI | manifest/ARSC/DEX parsing |
| Python | 3.12.16 | sandbox | analysis scripts |
| Node | 24.23.0 / pnpm 12.29.0 | nodejs.org | frontend |

Notes: no native libs in the target APK (pure Kotlin/Java). Decompile
errors: 22 (obfuscation artifacts, non-fatal). Decompressor symbolization
of small ints (R.styleable.*) proved UNRELIABLE — all constants were
recovered from raw `fill-array-data` payloads instead (EV-D-01).
