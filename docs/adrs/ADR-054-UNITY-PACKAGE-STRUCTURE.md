# ADR-054: Unity Package Structure

## Status

Accepted

## Context

The Unity SDK must be distributed as a UPM-compatible package. Unity Package Manager requires a specific directory layout with `package.json` manifest, `Runtime/`, `Editor/`, `Tests/`, `Samples~/`, and `Documentation~/` folders.

## Decision

The package follows the standard UPM layout:

```
adapters/unity/
├── Runtime/           # Runtime assemblies (C# wrapper, bindings)
├── Editor/            # Editor-only assemblies (setup window, diagnostics)
├── Plugins/           # Native libraries per platform
├── Tests/             # Runtime + Editor tests
├── Samples~/          # Sample projects (hidden from UPM by ~)
├── Documentation~/    # Package documentation
├── package.json       # UPM manifest
├── CHANGELOG.md
└── README.md
```

### Key decisions

1. **Runtime/Editor split**: Runtime code works in builds; Editor code only in the Unity Editor.
2. **Samples~ folder**: The tilde hides samples from UPM's asset pipeline; they're imported on demand.
3. **Plugins per platform**: Each platform gets its own subfolder matching Unity's plugin resolution.
4. **package.json**: Includes `samples` array referencing `Samples~/` subfolders.
5. **Distribution via .tgz**: The CLI packages the directory into a `.tgz` archive compatible with UPM's "Add package from tarball" feature.

## Consequences

- Works with Unity 2020.3 LTS and later via UPM.
- Editor tools are not included in player builds.
- Native libraries are automatically selected per platform.
- Samples are opt-in (not imported by default).

## Alternatives Considered

- **Single .dll**: Pre-compiled assembly is possible but limits customization.
- **Git dependency**: Requires public repo; tarball works offline.
- **Asset Store**: Additional distribution channel; UPM is primary.
