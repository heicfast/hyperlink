# Unknowns / unverified claims

| ID | Claim | Status | Verify via |
|---|---|---|---|
| U-1 | Connection parameters negotiated by device | Unverified | HCI trace (H-1) |
| U-2 | Semantic names for cmds 0x90–0xB7 and 0xDFAB/AC config bytes | Resolved for the data family (session 4): 0x90 name query (`F0`), 0x93 setting query (`k0`), 0x98 button-map (`H0`), 0x9A layout/3D (`G0`), 0xA5 turbo (`y0`), 0xA6 slide-screen (`J0`), 0xA7 macro (`I0`/`K0`), 0xB0 editor-op selector (`b1.A`: second byte = op mode); 0xB1–0xB7 op semantics still inferred | live capture (H-1) |
| U-3 | OTA END-frame chunk-count = last index | Unverified | H-3 |
| U-4 | Protocol revisions ("is_new_2_ver") wire differences | Partially mapped | multi-firmware rig |
| U-5 | Plain-form >16-byte frames rejected by device | Inferred (pad table bounds) | H-2 |
| U-6 | CK layout bitfield semantics (24-bit control word) | Partial (composite controls decoded) | H-4 + more call-site analysis |
| U-7 | RESOLVED (session 7, user-approved): cloud feature enabled by default; the endpoint owner granted third-party use | closed | — |
| U-11 | Cloud share-family JSON request bodies (get_share/get_data/delete) and remaining response beans (AddCloudBean/CloudDataBean/UpZipSuccessBean/VersionTestBean fields) — not yet extracted from the call sites | Open | call-site analysis + live capture |
| U-8 | Reference discards partial 0x1D replies (`b1.e1` case 29 runs `P0`/`V.remove` after `s0` even when the cache is incomplete); our assembler accumulates instead — divergence is strictly more robust, but the device's actual multi-frame 0x1D behaviour is unobserved | Divergence (deliberate) | HCI trace (H-1) |
| U-9 | Cmd 0xA4's reply handler is a no-op (`e1` case 164) — its purpose is unknown; typed as a param query without semantic name | Unverified | call-site analysis + H-1 |
| U-10 | Editor op modes (f2694g values 1–7, 99, 100, 102, 103) — which UI flow each mode drives; replies dispatch on it (e1 case 176) | Partially mapped (dispatch table extracted) | editor UI call-site analysis |

## Session-7 additions (firmware RE)

| Id | Item | Status |
|---|---|---|
| FW-1 | The OTA image is device-encrypted (entropy 7.46 bits/byte, all 256 byte values, no single-byte-XOR signature; short-distance repetition ~19% consistent with flash-image structure). The app streams it as-is; the bootloader decrypts. | Closed (analysis) |
| FW-2 | The JSMG product (vid=pid=1001) firmware v1.02 (2020-07-31) is the only catalogue entry reachable by scan; other vid/pid combos return 404 "匹配失败". | Closed (live scan) |
| FW-3 | The earlier PROTO-0006 CRC-16 spec was a reconstruction error — no 0xA001 CRC exists in the APK source; the real protocol (s1) uses sequence-numbered commands with no per-packet CRC. hl-firmware rewritten to the s1 evidence. | Closed (correction) |
| FW-4 | `mdf` metadata field = the firmware file's MD5 (verified: download digests to c8d2729699f8d198f5cd86a9caac336f = the entry's mdf). | Closed (live-verified) |
