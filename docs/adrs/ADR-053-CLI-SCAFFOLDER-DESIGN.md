# ADR-053: CLI Scaffolder Design

## Status

Accepted

## Context

Game client developers need a guided onboarding experience when integrating the MusterBox SDK. The CLI must support both interactive (wizard-style) and non-interactive (CI/CD) modes.

## Decision

The CLI scaffolder uses `dialoguer` for interactive prompts:

- **Init**: Step-by-step wizard collecting project name, game ID, environment, target engines. Generates config, manifest, and sample code.
- **Login**: Mock authentication storing session in `~/.musterbox/session.json`.
- **Configure**: Interactive config editing with current values as defaults; supports `set key=value` for non-interactive.
- **Validate**: Uses existing validation from `musterbox-config`; supports `--strict` and `--json`.
- **Doctor**: Checks Rust toolchain, workspace, config, native libs, Unity/Godot detection.
- **Build**: Shells out to `cargo build` with target flags; reports results.
- **Package**: Assembles Unity package directory and creates `.tgz` via `flate2` + `tar`.

### Design principles

1. All commands are backend-independent — no network calls.
2. Interactive and non-interactive modes share the same code paths.
3. All user-facing output is plain text (no color codes required).
4. Exit codes follow conventions (0 = success, 1 = error).
5. JSON output is available for machine consumption.

## Consequences

- New developers can onboard in under 30 seconds (`musterbox init`).
- CI/CD pipelines use `--non-interactive` and `--json` flags.
- Doctor command provides actionable recommendations.
- Build command documents cross-compilation requirements.

## Alternatives Considered

- **Standalone installer binary**: CLI integration keeps everything in one tool.
- **Web-based wizard**: Requires backend; CLI is offline-first.
- **YAML generator**: TOML is the canonical format; YAML adds complexity.
