# MusterBox CLI — Command Reference

## `musterbox init`

Interactive project initialization.

```bash
musterbox init [OPTIONS]
```

Options:
- `--non-interactive` — Skip prompts, use flags
- `--project-name <NAME>` — Project name
- `--game-id <ID>` — Game ID
- `--environment <ENV>` — sandbox, staging, or production
- `-o, --output <DIR>` — Output directory (default: `./musterbox-integration`)

Creates: `musterbox.toml`, `integration-manifest.json`, engine sample code.

## `musterbox login`

Mock authentication (no real backend).

```bash
musterbox login [OPTIONS]
```

Options:
- `--token <TOKEN>` — Token for non-interactive login

Stores session in `~/.musterbox/session.json`.

## `musterbox logout`

Clear local session.

```bash
musterbox logout
```

## `musterbox configure`

Interactive configuration editing.

```bash
musterbox configure --file musterbox.toml
```

Non-interactive updates:

```bash
musterbox configure set game.environment=production sdk.log_level=debug
```

## `musterbox validate`

Configuration validation.

```bash
musterbox validate [OPTIONS]
```

Options:
- `-f, --file <PATH>` — Config file path (default: `musterbox.toml`)
- `--strict` — Strict validation mode
- `--json` — JSON output for programmatic use

## `musterbox doctor`

Environment diagnostics.

```bash
musterbox doctor [OPTIONS]
```

Checks: Rust toolchain, Cargo workspace, configuration, native libraries, Unity/Godot installation.

## `musterbox build`

Build native libraries.

```bash
musterbox build [OPTIONS]
```

Options:
- `-t, --target <TARGET>` — `all`, `windows`, `macos`, `linux`, `android`, `ios`
- `-r, --release` — Release mode build

## `musterbox package unity`

Create Unity SDK package archive.

```bash
musterbox package unity [OPTIONS]
```

Options:
- `-o, --output <PATH>` — Output `.tgz` path (default: `./dist/musterbox-unity-1.0.0.tgz`)

## `musterbox package godot`

Placeholder for Godot adapter (Prompt 10).

```bash
musterbox package godot
```
