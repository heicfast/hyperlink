# Evidence 00 — Artifact inventory

- **Date:** 2026-12-15
- **Analyst:** session 1
- **Reference material location:** outside this repository (never commit;
  clean-room rule §2.5). Hash below identifies the analysed artifact.

| Item | Value |
|---|---|
| Archive | `port.zip` (received 2026-12-15) |
| SHA-256 | `44e70c3d919658a18a2031c730d8b028979d7f9a2148573d8a5f45585fd34c93` |
| Inner APK | `KeyLinker.apk`, 27,874,728 bytes (zip also contained the APK's own extracted tree: AndroidManifest.xml, classes.dex 8,002,640 bytes, res/, assets/, META-INF/, kotlin/, okhttp3/) |
| Files in extracted tree | 1,609 |
| Native libraries | **none** (no `lib/*.so` — entire implementation is Java/Kotlin in classes.dex) |

## Provenance note

The archive was supplied by the project owner for interoperability
analysis. No part of it is redistributed in this repository; this
directory contains *reports about* the artifact, written in our own words,
plus byte-level interoperability facts (UUIDs, opcodes, tables) that
clean-room rules explicitly allow (§2.2). All extraction scripts live
outside the repo (`/home/z/my-project/scripts/`, not committed) — see
`docs/agents/` session logs for the commands used.
