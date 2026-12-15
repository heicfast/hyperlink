# Spec: PROTO-0008 — Vendor cloud HTTP API

- **Status:** DRAFT (contract evidenced; access policy is an open legal
  question — see docs/legal/OPEN_QUESTIONS.md)
- **Evidence:** EV-G-01, EV-G-02

## Summary

The reference app reaches one catalogue host. It is used for: firmware
catalogue, app-update check, cloud share/upload of configuration packs,
macro game list. No analytics/telemetry endpoints were found in the
analysed build (EV-G-02); our client implements none beyond the feature
endpoints, and only on explicit user action.

Base: `https://gpcloud.smart-one.cn/` (test and normal channels point at
the same host in the analysed build).

## Endpoints

| Method & path | Params / body | Response |
|---|---|---|
| `GET g/admin/version` | `vid`, `pid`, `version`, `ip`, `mac`, `time`, `phone` | OTA info: `version`, `version_remark`, `md5` (key `mdf`), `download_url`, `file_name`, `vid`, `pid` |
| `GET g/admin/app_version` | `t`, `version`, `lang` | app version: `code`, `description`, `path`, `size`, `version`, `force` |
| `POST g/admin/upload_kbs_data` | config pack | share code / success |
| `POST g/admin/get_kbs_data` | share code | config pack (CK line) |
| `POST g/admin/get_share_kbs` / `delete_share_kbs` | share code | list / ack |
| `POST g/admin/upload_cloud_data` / `get_cloud_data` / `get_share_cloud` / `delete_share_cloud` | config pack / code | "zhiLian" line equivalents |
| `POST g/admin/get_macro_data` | game selector | macro sequence pack (per-game) |

Bodies are form-encoded (`w3.a0` wrappers, Retrofit `@Body`); responses
are JSON wrapped in a common envelope (`code`/`description` + payload).

## Desktop policy (ours)

- Requests only on explicit user action (check for updates, open cloud
  library, share/export).
- TLS verification mandatory; no pinning yet (no pin evidence).
- No IP/MAC/phone identifiers sent until privacy review is approved;
  the desktop client sends only `vid`, `pid`, `version` (tracked in
  docs/privacy/NETWORK_USE.md).

## Open questions

1. Terms of service for catalogue access (docs/legal/OPEN_QUESTIONS.md).
2. Rate limits / auth tokens — none evidenced in the analysed build.
