# Unknowns / unverified claims

| ID | Claim | Status | Verify via |
|---|---|---|---|
| U-1 | Connection parameters negotiated by device | Unverified | HCI trace (H-1) |
| U-2 | Semantic names for cmds 0x90–0xB7 and 0xDFAB/AC config bytes | Inferred from call sites | live capture (H-1) |
| U-3 | OTA END-frame chunk-count = last index | Unverified | H-3 |
| U-4 | Protocol revisions ("is_new_2_ver") wire differences | Partially mapped | multi-firmware rig |
| U-5 | Plain-form >16-byte frames rejected by device | Inferred (pad table bounds) | H-2 |
| U-6 | CK layout bitfield semantics (24-bit control word) | Partial (composite controls decoded) | H-4 + more call-site analysis |
| U-7 | Cloud endpoint terms for third-party catalogue access | Open question | owner legal review |
