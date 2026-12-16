# Spec: PROTO-0008 — Vendor cloud HTTP API

- **Status:** LIVE-VERIFIED (2026-12-16: every request body below was
  exercised against the production service; access approved per U-7)
- **Evidence:** EV-G-01, EV-G-02; session-8 live capture (OTA catalogue
  census, app_version, get_cloud_data, get_macro_data, share-zip
  download/unzip)

## Summary

The reference app reaches one catalogue host. It is used for: firmware
catalogue, app-update check, cloud share/upload of configuration packs,
macro game list. No analytics/telemetry endpoints were found in the
analysed build (EV-G-02); our client implements none beyond the feature
endpoints, and only on explicit user action.

Base: `https://gpcloud.smart-one.cn/` (test and normal channels point at
the same host in the analysed build). The service rate-limits bursts
with transient 404s; file downloads reject non-browser user agents.

## Endpoints

| Method & path | Params / body | Response |
|---|---|---|
| `GET g/admin/version` | `vid`, `pid`, `version` (the device profile's 4-digit form, e.g. `0103`), `ip`, `mac`, `time`, `phone` | OTA info: `version`, `version_remark`, `mdf` (= the file's MD5), `download_url`, `file_name`, `file_display_name`, `logo_url`, `photo_url`, `vid`, `pid`, `is_debug`. Returns an entry only when the queried version is OLDER than the catalogued one (`version=0` always returns any entry; newer/equal → "已是最新" with empty data). |
| `GET g/admin/app_version` | `t` (`android`/`ios`), `version` (int version code), `lang` (`chs`/`en`) | app version: `version_name`, `version_code`, `version_type`, `description`, `download_url`, `file_name`, `file_size` (int), `is_force`, `update_time`, `v` (echoes the query). Live: latest Android = `KeyLinker_373_3.73.apk` (code 373). A miss returns "已是最新" with empty data. |
| `POST g/admin/upload_kbs_data` | multipart form (see below) | share code / success (`UpZipSuccessBean`) |
| `POST g/admin/get_kbs_data` | JSON `{is_public, vid?, pid?, vc?, phone_size?, phone_lang?}` | config-pack list (CK line) |
| `POST g/admin/get_share_kbs` / `delete_share_kbs` | JSON `{"share_code": "…"}` | list / ack |
| `POST g/admin/upload_cloud_data` / `get_cloud_data` / `get_share_cloud` / `delete_share_cloud` | same shapes as the `…_kbs` family ("zhiLian" line) | same shapes |
| `POST g/admin/get_macro_data` | JSON `{vid, pid, device_type, lang}` | macro list: `name`, `parent_name`, `type`, `macro_data` (a JSON-encoded STRING), `device_type`, `is_public` |

Bodies are JSON (`w3.a0` + Retrofit `@Body`; evidence
`ConnectionActivity:3137/2364`, `z1/f.java:107`); uploads are
`multipart/form-data`. Responses are JSON wrapped in a common envelope
(`code`/`msg` + `data`).

Live facts (2026-12-16):

- `get_cloud_data` with `{is_public:1}` returns the FULL public
  catalogue — 18,989 entries, each with the sharing device's
  `vid`/`pid`/`version` (a 148-profile device census; firmware 1.00–
  1.26 in the wild). The body's `page`/`limit` keys are IGNORED;
  `phone_size`/`phone_lang` filter (6.5/ENG → 3,137 entries).
- The OTA catalogue has SEVEN entries: vid `1001` × pid `0001` (fw
  1.11), `0002` (1.04), `0003` (1.01), `0005` (1.09), `0009` (1.11),
  `1001` (1.02, JSMG), `2001` (2.25, `.fot`, 2023-01-07). Only the
  JSMG file survives server-side; the other six download URLs return
  404 "File not found.".
- Share zips (`download_url`): AES-encrypted with the fixed password
  `zhiXuKeylinker123` (evidence: the zip4j calls,
  `ConnectionActivity:1350/2558/3409`). Contents: `<dir>/data.txt`
  (the layout JSON — `locations` = 20-byte 0x18 chunks,
  `Locations3D` = 13-byte 0x1A chunks, `turboData`, `slidingScreenData`,
  `macroData`, `pressureGunData`, `macroPressTriggerData`, `name`,
  `path`, `pid`, `vid`, `version`, `resolution`) + `background.png` +
  `icon.png`. `mdf` = the zip's MD5 (verified).

## Desktop policy (ours)

- Requests only on explicit user action (check for updates, open cloud
  library, share/export).
- TLS verification mandatory; no pinning yet (no pin evidence).
- No IP/MAC/phone identifiers sent until privacy review is approved;
  the desktop client sends only `vid`, `pid`, `version` (tracked in
  docs/privacy/NETWORK_USE.md).

## Open questions

1. ~~Terms of service for catalogue access~~ — approved (U-7).
2. Rate limits / auth tokens — none evidenced; the service throttles
   bursts (transient 404s) and blocks non-browser user agents on file
   downloads.
3. `delete_share_*` — typed but deliberately unexercised (it destroys
   cloud data; no safe live test exists).
