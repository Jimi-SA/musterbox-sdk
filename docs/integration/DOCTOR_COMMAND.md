# Doctor Command

## Overview

`musterbox doctor` is an environment diagnostics command that verifies the SDK's prerequisites before development or integration. It runs a series of local checks and prints a pass/fail report with actionable recommendations. The command operates entirely locally and never contacts a backend.

## Usage

```bash
# Standard checks
musterbox doctor

# Verbose output (additional optional checks)
musterbox doctor --verbose

# Point at a specific config file
musterbox doctor --config path/to/musterbox.toml
```

Options:

- `-c, --config <PATH>` — configuration file to validate (default: `musterbox.toml`)
- `--verbose` — include optional checks (e.g., Godot detection)

## Checks Run

| Check | Verbose only | Description |
|---|---|---|
| Rust toolchain | No | Runs `rustc --version`; fails if Rust is missing |
| Cargo workspace | No | Verifies `Cargo.toml` exists (must run from workspace root) |
| Configuration | No | Parses and validates `musterbox.toml` in standard mode |
| Native libraries | No | Looks for `libmusterbox_ffi` builds in `target/debug` and `target/release` |
| Engine detection | No | Detects installed Unity editors and Unity Hub |
| Godot | Yes | Runs `godot --version` when `--verbose` is set |

### Check Statuses

The `diagnostics` crate models results with four statuses:

| Status | Meaning |
|---|---|
| `pass` | Prerequisite satisfied |
| `fail` | Hard requirement missing; blocks development |
| `warn` | Optional requirement missing (engine, native libs) |
| `skip` | Check not run (e.g., verbose-only check without `--verbose`) |

## Recommendations Output

When any check fails, the command prints a `Recommendations:` section listing concrete fixes:

```
Checking environment...

  Rust toolchain: rustc 1.85.0 (d30b3dc68 2025-02-07)
  Cargo workspace: valid
  Configuration: INVALID (musterbox.toml)
    game.environment must be one of sandbox, staging, production
  Native libraries: not built
  Unity: 2022.3.21f1 (detected)

Diagnostics:
  SDK version:     0.1.0
  ABI version:     1.0.0
  Protocol:        1.0

Recommendations:
  • Run `musterbox build` to rebuild native libraries
```

Common recommendations:

- Install Rust from `https://rustup.rs` when the toolchain is missing.
- Run from the workspace root when `Cargo.toml` is not found.
- Run `musterbox build` when native libraries are not built.
- Install Unity 2020.3 LTS or later for Unity integration.

The final line prints `All checks passed.` when every check succeeds.

## CI Usage

`musterbox doctor` is suitable for pre-flight validation in CI. It fails (non-zero exit) when a hard requirement is missing, so gate jobs on it before building:

```yaml
- name: Environment check
  run: musterbox doctor
```

For engine-dependent steps, pair it with `musterbox build`:

```yaml
- name: Doctor
  run: musterbox doctor
- name: Build native libraries
  run: musterbox build --target all --release
```

Notes for CI:

- Run from the workspace root so the workspace check passes.
- Provide a config file with `--config` or generate one with `musterbox init --non-interactive`.
- Native library and engine checks are `warn` (not `fail`), so they do not block the build step.

## See Also

- [`OBSERVABILITY_GUIDE.md`](./OBSERVABILITY_GUIDE.md)
- [`DIAGNOSTIC_BUNDLES.md`](./DIAGNOSTIC_BUNDLES.md)
- [`CLI_COMMANDS.md`](./CLI_COMMANDS.md)
