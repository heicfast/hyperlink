## Linked items
- Parity matrix row(s): P-XXX
- Spec(s): PROTO-XXXX

## Checklist
- [ ] No vendor code, strings, assets or identifiers (clean-room check passed: `cargo run -p xtask -- cleanroom`)
- [ ] Every new protocol constant cites its spec and has a test
- [ ] No `unwrap`/`expect`/`panic` on runtime paths; no new `unsafe`
- [ ] Dependencies are latest stable; `docs/deps/VERSIONS.md` updated
- [ ] Tests added/updated; fuzz targets updated for parser changes
- [ ] Docs/ADR updated where applicable
- [ ] UI: keyboard path works, i18n keys added, dark + light verified
