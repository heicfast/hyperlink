# ADR-0005: our own JSON profile schema

The reference stores profiles as Java-serialized objects in prefs
(EV-F-02) — not portable. Hyperlink defines a versioned JSON schema
(`hl-mapping::MappingProfile`, v1) with validation and migrations; a
read-only importer for the vendor's *cloud* pack format is a separate
future feature behind PROTO-0008 verification.
