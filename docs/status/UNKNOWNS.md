# Unknowns / unverified claims

| ID | Claim | Status | Verify via |
|---|---|---|---|
| U-1 | Connection parameters negotiated by device | Unverified | HCI trace (H-1) |
| U-2 | Semantic names for cmds 0x90–0xB7 and 0xDFAB/AC config bytes | Resolved for the data family (session 4): 0x90 name query (`F0`), 0x91 handshake → device profile (`b1.S0`, session 8), 0x93 setting query (`k0`), 0x98 button-map (`H0`), 0x9A layout/3D (`G0`), 0xA5 turbo (`y0`), 0xA6 slide-screen (`J0`), 0xA7 macro (`I0`/`K0`), 0xB0 editor-op selector (`b1.A`: second byte = op mode); 0xB1–0xB7 op semantics still inferred | live capture (H-1) |
| U-3 | OTA END-frame chunk-count = last index | Unverified | H-3 |
| U-4 | Protocol revisions ("is_new_2_ver") wire differences | Partially mapped — the flags byte of the 0x91 profile now decodes `is_new_2_ver` (session 8, `b1.S0`); the per-revision wire deltas remain unobserved | multi-firmware rig |
| U-5 | Plain-form >16-byte frames rejected by device | Inferred (pad table bounds) | H-2 |
| U-6 | CK layout bitfield semantics (24-bit control word) | Partial (composite controls decoded) | H-4 + more call-site analysis |
| U-7 | RESOLVED (session 7, user-approved): cloud feature enabled by default; the endpoint owner granted third-party use | closed | — |
| U-8 | Reference discards partial 0x1D replies (`b1.e1` case 29 runs `P0`/`V.remove` after `s0` even when the cache is incomplete); our assembler accumulates instead — divergence is strictly more robust, but the device's actual multi-frame 0x1D behaviour is unobserved | Divergence (deliberate) | HCI trace (H-1) |
| U-9 | Cmd 0xA4's reply handler is a no-op (`e1` case 164) — its purpose is unknown; typed as a param query without semantic name | Unverified | call-site analysis + H-1 |
| U-10 | Editor op modes (f2694g values 1–7, 99, 100, 102, 103) — which UI flow each mode drives; replies dispatch on it (e1 case 176) | Partially mapped (dispatch table extracted) | editor UI call-site analysis |
| U-11 | RESOLVED (session 8): all cloud request bodies extracted and live-verified — `get_cloud_data` `{is_public, vid?, pid?, vc?, phone_size?, phone_lang?}`, `get_share_cloud` `{"share_code"}`, `get_macro_data` `{vid, pid, device_type, lang}`, `app_version` `?t=android&version=<code>&lang=chs|en`; every response bean decoded (ShareEntry / ShareList / MacroGame / AppVersion / OTABean1) | closed | live capture (2026-12-16) |

## Session-7 additions (firmware RE)

| Id | Item | Status |
|---|---|---|
| FW-1 | The OTA image is device-encrypted (entropy 7.46 bits/byte, all 256 byte values, no single-byte-XOR signature; short-distance repetition ~19% consistent with flash-image structure). The app streams it as-is; the bootloader decrypts. | Closed (analysis) |
| FW-2 | CORRECTED (session 8): the earlier "JSMG is the only catalogue entry" claim was wrong — scanning all 148 real-world (vid,pid) profiles from the public cloud census found SEVEN entries: vid 1001 × pid {0001→fw 1.11, 0002→1.04, 0003→1.01, 0005→1.09, 0009→1.11, 1001→1.02 (JSMG), 2001→2.25 (.fot, 2023-01-07)}. Only the JSMG v1.02 file survives server-side; the other six return 404 "File not found." (removed). The service also rate-limits bursts with transient 404s. | Closed (live scan, corrected) |
| FW-3 | The earlier PROTO-0006 CRC-16 spec was a reconstruction error — no 0xA001 CRC exists in the APK source; the real protocol (s1) uses sequence-numbered commands with no per-packet CRC. hl-firmware rewritten to the s1 evidence. | Closed (correction) |
| FW-4 | `mdf` metadata field = the firmware file's MD5 (verified: download digests to c8d2729699f8d198f5cd86a9caac336f = the entry's mdf). | Closed (live-verified) |

## Session-8 additions (cloud census + crash post-mortem)

| Id | Item | Status |
|---|---|---|
| C-1 | The public cloud-layout catalogue exposes 18,989 entries with `is_public:1` (no vid/pid filter) — every entry carries its device's vid/pid/firmware-version, giving a 148-profile device census (fw 1.00–1.26 in the wild; the app's About popup and OTA query are fed by the same profile block). The `phone_size`/`phone_lang` body fields filter (6.5/ENG → 3,137 entries); `page`/`limit` body keys are ignored by the server (it returns everything). | Closed (live, 2026-12-16) |
| C-2 | Every shared-layout zip is AES-encrypted with the fixed password `zhiXuKeylinker123` (evidence: the zip4j calls at `ConnectionActivity:1350`/`2558`/`3409`; verified live). Payload = `<dir>/data.txt` (the layout JSON: `locations` = 20-byte 0x18 chunks, `Locations3D` = 13-byte 0x1A chunks, plus turbo/slide/macro/press-gun families) + `background.png` + `icon.png`. `mdf` = the zip's MD5. | Closed (live-verified) |
| C-3 | The "v1.0.3" firmware the app reports: the device profile version decodes as `major.minor` with unpadded major + padded minor (e.g. bytes `01 03` → `1.03`, OTA query form `0103`); the OTA catalogue returns an entry only when the queried version is OLDER than the catalogued one (query `0` always returns any entry; query ≥ catalog → "已是最新"). | Closed (parse evidence + live semantics) |
| C-4 | v1.0.0 Windows crash-on-open root cause: `tokio::spawn` called on the main thread inside the Tauri setup closure panics ("must be called from the context of a Tokio 1.x runtime") before any window appears. Fixed by spawning the inspector drain via `tauri::async_runtime::spawn` (works from any thread via the global runtime handle). Regression test: `hl-app-core/tests/startup_spawn_panic.rs`. The `windows-smoke` CI workflow now installs and launches every release build on a real Windows runner and fails unless the frontend mounts. | Closed (fixed + gated) |
| C-5 | v1.0.0 second defect: the release workflow built WITHOUT the `ble` feature (`tauri build` vs CI's `--features ble`), so the shipped installer had no real device path (Scan/Connect dead). `ble` is now a default feature of the desktop crate and the release workflow passes `--features ble` explicitly. | Closed (fixed + gated) |
