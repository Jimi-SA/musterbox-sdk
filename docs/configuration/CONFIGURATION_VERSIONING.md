# Configuration Versioning

## Schema Version

The `schema_version` field controls the configuration format version. This is separate from the SDK crate version.

### Current Version

**Version 1** — Initial stable release.

### Version Policy

- **Patch bumps** (1.0 → 1.1): New optional fields with defaults, backward compatible
- **Minor bumps** (1.x → 2.0): Breaking changes to field semantics, type changes
- **Major bumps**: Reserved for fundamental format changes

### Migration

When a new schema version is released:
1. The SDK supports loading both old and new versions
2. Old versions emit a deprecation warning
3. After 6 months, old version support is removed
4. Migration guides are provided for each version change

### Checking Your Version

```bash
musterbox config inspect | grep schema_version
```

### Generating Current Version

```bash
musterbox config generate --schema-version 1 > musterbox.toml
```

## Crate Version

The `musterbox-config` crate follows [Semantic Versioning](https://semver.org/):
- **MAJOR**: Breaking API changes
- **MINOR**: New functionality, backward compatible
- **PATCH**: Bug fixes, no API changes

## Fingerprinting

Configuration fingerprints are computed from the **normalized** configuration. They change when:
- Any field value changes
- The schema version changes
- Whitespace is normalized

They do NOT change when:
- Comments are added/removed
- Field order changes
- Default values are used vs. explicitly set
