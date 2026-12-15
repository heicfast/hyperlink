# Threat model v0

| Threat | Surface | Mitigation (status) |
|---|---|---|
| Malicious device | BLE central | checksum+codec already reject malformed frames silently (spec-accurate); command allow-list planned in session layer |
| Malicious firmware file | OTA engine | MD5 per catalogue + chunk CRC-16 verified; engine refuses END before all chunks ack; **hardware-verification still pending** |
| Malicious profile file | hl-mapping | schema validation: counts, bounds, duplicate ids; no code execution from JSON |
| Malicious local process | Tauri IPC | capability file allows only core defaults; commands are typed and validated; no shell/fs/http permissions |
| Supply chain | deps | nightly cargo-audit/cargo-deny; actions pinned by SHA; lockfiles committed |
| Update-channel tampering | Tauri updater | updater not enabled yet; when added: signature scheme + keys in CI only |

Open: fuzz campaigns (targets scaffolded, runs pending), unsafe audit
(currently zero unsafe in tree).
