# MusterBox CLI — Command Reference

The `musterbox` CLI is the developer entry point for the MusterBox SDK. This
reference is generated from the actual clap definitions — run
`musterbox <command> --help` for the authoritative help for your installed
version.

```bash
Usage: musterbox <COMMAND>

Commands:
  version         Display SDK version information
  workspace-info  Display workspace crate inventory and status
  config          Configuration management commands
  transport       Transport commands
  protocol        Protocol management commands
  session         Session security commands
  web-socket      WebSocket event plane commands
  pipeline        Outbound pipeline commands
  storage         Storage journal commands
  sdk             SDK introspection commands
  init            Interactive project initialization
  login           Authenticate against the MusterBox backend
  logout          Logout and clear local session
  configure       Configuration management
  validate        Validate configuration file
  doctor          Environment diagnostics
  build           Build native libraries
  package         Package management commands
  testkit         Testkit operations
  diagnostics     Diagnostics commands
  security        Security commands
  certify         Run the production certification suite
```

## Introspection

### `musterbox version`

Display SDK version information.

```bash
musterbox version
```

### `musterbox workspace-info`

Display workspace crate inventory and status.

```bash
musterbox workspace-info
```

### `musterbox sdk version`

Display SDK version, protocol version, and ABI version.

```bash
musterbox sdk version
```

### `musterbox sdk abi-version`

Display only the ABI version (for engine adapter compatibility checks).

```bash
musterbox sdk abi-version
```

### `musterbox sdk smoke-test`

Initialize SDK, start, submit a test event, poll, shut down. Verifies the full
local lifecycle end-to-end.

```bash
musterbox sdk smoke-test [OPTIONS]
```

Options:
- `-c, --config <CONFIG>` — Path to configuration file (default: `musterbox.toml`)

## Configuration

### `musterbox config validate`

Validate a configuration file.

```bash
musterbox config validate [OPTIONS]
```

Options:
- `-f, --file <FILE>` — Path to configuration file (default: `musterbox.toml`)

### `musterbox config inspect`

Display redacted configuration contents.

```bash
musterbox config inspect [OPTIONS]
```

Options:
- `-f, --file <FILE>` — Path to configuration file (default: `musterbox.toml`)

### `musterbox config generate`

Generate a default configuration file.

```bash
musterbox config generate [OPTIONS]
```

Options:
- `-s, --schema-version <SCHEMA_VERSION>` — Schema version to use (default: `1`)
- `--json` — JSON output for programmatic use

### `musterbox config schema`

Output the JSON Schema for configuration.

```bash
musterbox config schema
```

### `musterbox init`

Interactive project initialization. Creates `musterbox.toml`,
`integration-manifest.json`, and engine sample code.

```bash
musterbox init [OPTIONS]
```

Options:
- `--non-interactive` — Non-interactive mode
- `--project-name <PROJECT_NAME>` — Project name (non-interactive mode)
- `--game-id <GAME_ID>` — Game ID (non-interactive mode)
- `--environment <ENVIRONMENT>` — Target environment (`sandbox`, `staging`, `production`)
- `-o, --output <OUTPUT>` — Output directory (default: `./musterbox-integration`)

### `musterbox configure`

Configuration management (legacy interactive entry point; prefer `config`).

```bash
musterbox configure <COMMAND>

Commands:
  init       Interactive project setup
  login      Authenticate against the MusterBox backend
  logout     Logout and clear local session
  configure  Configuration management
  set        Non-interactive config updates
```

Non-interactive updates:

```bash
musterbox configure set game.environment=production sdk.log_level=debug
```

### `musterbox validate`

Validate a configuration file (CI-friendly).

```bash
musterbox validate [OPTIONS]
```

Options:
- `-f, --file <FILE>` — Path to configuration file (default: `musterbox.toml`)
- `--strict` — Strict mode for CI/CD
- `--json` — JSON output for programmatic use

## Authentication / Session

### `musterbox login`

Authenticate against the MusterBox backend.

```bash
musterbox login [OPTIONS]
```

Options:
- `-c, --config <CONFIG>` — Path to configuration file (default: `musterbox.toml`)
- `--token <TOKEN>` — Auth token for non-interactive login

Stores the session in `~/.musterbox/session.json`.

### `musterbox logout`

Logout and clear local session.

```bash
musterbox logout
```

### `musterbox session authenticate`

Authenticate with explicit credentials.

```bash
musterbox session authenticate --game-id <GAME_ID> --identifier <IDENTIFIER> --password <PASSWORD> [OPTIONS]
```

Options:
- `-c, --config <CONFIG>` — Path to configuration file (default: `musterbox.toml`)
- `-g, --game-id <GAME_ID>` — Game ID
- `-i, --identifier <IDENTIFIER>` — Account identifier (email or username)
- `-p, --password <PASSWORD>` — Account password

### `musterbox session status`

Show the current session status.

```bash
musterbox session status [OPTIONS]
```

Options:
- `-c, --config <CONFIG>` — Path to configuration file (default: `musterbox.toml`)

### `musterbox session logout`

Logout the current session.

```bash
musterbox session logout [OPTIONS]
```

Options:
- `-c, --config <CONFIG>` — Path to configuration file (default: `musterbox.toml`)

## Transport

### `musterbox transport ping`

Ping a control-plane endpoint and measure latency.

```bash
musterbox transport ping <URL> [OPTIONS]
```

Arguments:
- `<URL>` — URL to ping (e.g. `https://sandbox-api.musterbox.dev/health`)

Options:
- `--count <COUNT>` — Number of pings to send (default: `3`)
- `--timeout <TIMEOUT>` — Timeout in seconds for each request (default: `5`)

### `musterbox transport diagnose`

Diagnose transport connectivity from config.

```bash
musterbox transport diagnose [OPTIONS]
```

Options:
- `-c, --config <CONFIG>` — Path to MusterBox configuration file (default: `musterbox.toml`)

## Protocol

### `musterbox protocol version`

Display current protocol version.

```bash
musterbox protocol version [OPTIONS]
```

Options:
- `--json` — JSON output for programmatic use

### `musterbox protocol registry`

List registered message kinds.

```bash
musterbox protocol registry
```

### `musterbox protocol validate`

Validate a JSON protocol message file.

```bash
musterbox protocol validate --file <FILE>
```

### `musterbox protocol inspect`

Inspect a JSON protocol message (pretty-print + metadata extraction).

```bash
musterbox protocol inspect --file <FILE>
```

### `musterbox protocol canonicalize`

Output canonical JSON form (JCS deterministic).

```bash
musterbox protocol canonicalize --file <FILE>
```

### `musterbox protocol fingerprint`

Compute SHA-256 fingerprint of a JSON file.

```bash
musterbox protocol fingerprint --file <FILE>
```

### `musterbox protocol schema`

Output the JSON Schema for protocol messages.

```bash
musterbox protocol schema
```

### `musterbox protocol negotiate`

Simulate compatibility negotiation between two capability sets.

```bash
musterbox protocol negotiate [OPTIONS]
```

Options:
- `-l, --local-versions <LOCAL_VERSIONS>` — Local supported versions, comma-separated (default: `1.0`)
- `-r, --remote-versions <REMOTE_VERSIONS>` — Remote supported versions, comma-separated (default: `1.0`)

## WebSocket Event Plane

### `musterbox web-socket diagnose`

Diagnose the event plane connection.

```bash
musterbox web-socket diagnose [OPTIONS]
```

Options:
- `-c, --config <CONFIG>` — Path to configuration file (default: `musterbox.toml`)

### `musterbox web-socket resume-simulate`

Simulate a resume-from-cursor sequence.

```bash
musterbox web-socket resume-simulate [OPTIONS]
```

Options:
- `-c, --config <CONFIG>` — Path to configuration file (default: `musterbox.toml`)

## Pipeline

### `musterbox pipeline status`

Show outbound pipeline status.

```bash
musterbox pipeline status [OPTIONS]
```

Options:
- `-c, --config <CONFIG>` — Path to configuration file (default: `musterbox.toml`)

### `musterbox pipeline drain`

Drain the outbound pipeline.

```bash
musterbox pipeline drain [OPTIONS]
```

Options:
- `-c, --config <CONFIG>` — Path to configuration file (default: `musterbox.toml`)

## Storage Journal

### `musterbox storage inspect`

Display storage diagnostics and event counts.

```bash
musterbox storage inspect [OPTIONS]
```

Options:
- `-d, --db <DB>` — Path to SQLite database (default: in-memory journal)
- `--json` — JSON output for programmatic use

### `musterbox storage verify`

Verify database integrity and schema version.

```bash
musterbox storage verify --db <DB>
```

### `musterbox storage smoke`

Run a full journal lifecycle smoke test (append → claim → ack → release).

```bash
musterbox storage smoke
```

### `musterbox storage recover`

Recover expired claims back to pending.

```bash
musterbox storage recover --db <DB>
```

### `musterbox storage compact`

Run retention and compaction.

```bash
musterbox storage compact --db <DB> [OPTIONS]
```

Options:
- `--dry-run` — Show what would be done without making changes

### `musterbox storage fixtures`

Load deterministic test fixture events.

```bash
musterbox storage fixtures --db <DB> [OPTIONS]
```

Options:
- `--test-data` — Required acknowledgement that test data should be loaded

## Diagnostics

### `musterbox doctor`

Environment diagnostics (toolchain, workspace, configuration, native libs).

```bash
musterbox doctor [OPTIONS]
```

Options:
- `-c, --config <CONFIG>` — Path to configuration file (default: `musterbox.toml`)
- `--verbose` — Verbose mode — include detailed diagnostics and engine checks

### `musterbox diagnostics generate`

Generate a diagnostic bundle.

```bash
musterbox diagnostics generate [OPTIONS]
```

Options:
- `-o, --output <OUTPUT>` — Output directory (default: `target/diagnostics`)
- `--include-logs` — Include log files
- `--include-metrics` — Include metrics
- `--include-files <INCLUDE_FILES>` — Include additional files

### `musterbox diagnostics health`

Run health checks.

```bash
musterbox diagnostics health [OPTIONS]
```

Options:
- `--json` — JSON output
- `--check <CHECK>` — Run a single check by name
- `--watch` — Watch mode

## Build & Package

### `musterbox build`

Build native libraries.

```bash
musterbox build [OPTIONS]
```

Options:
- `-t, --target <TARGET>` — Target platform (`all`, `windows`, `macos`, `linux`, `android`, `ios`) (default: `all`)
- `-r, --release` — Build in release mode

### `musterbox package unity`

Package the Unity SDK as a `.tgz` archive.

```bash
musterbox package unity [OPTIONS]
```

Options:
- `-o, --output <OUTPUT>` — Output path for the `.tgz` archive (default: `./dist/musterbox-unity-1.0.0.tgz`)

### `musterbox package godot`

Package the Godot adapter.

```bash
musterbox package godot
```

## Testkit

### `musterbox testkit run-contracts`

Run the protocol contract suite.

```bash
musterbox testkit run-contracts [OPTIONS]
```

Options:
- `-s, --suite <SUITE>` — Suite to run (default: `all`)
- `-j, --json` — JSON output
- `--verbose` — Verbose output

### `musterbox testkit start-headless`

Start a headless test runtime.

```bash
musterbox testkit start-headless [OPTIONS]
```

Options:
- `-p, --port <PORT>` — Port to bind (default: `0` = ephemeral)
- `-c, --config <CONFIG>` — Configuration file
- `--timeout-secs <TIMEOUT_SECS>` — Timeout in seconds (default: `30`)

### `musterbox testkit generate-fixtures`

Generate protocol test fixtures.

```bash
musterbox testkit generate-fixtures --output <OUTPUT> [OPTIONS]
```

Options:
- `-o, --output <OUTPUT>` — Output directory
- `-f, --fixture-type <FIXTURE_TYPE>` — Fixture type (default: `all`)
- `-c, --count <COUNT>` — Number of fixtures (default: `1`)
- `--pretty` — Pretty-print JSON

### `musterbox testkit run-failure-simulation`

Run failure-injection simulation.

```bash
musterbox testkit run-failure-simulation [OPTIONS]
```

Options:
- `-i, --iterations <ITERATIONS>` — Number of iterations (default: `10`)
- `-s, --scenario <SCENARIO>` — Scenario to run (default: `all`)
- `--verbose` — Verbose output

## Security

### `musterbox security audit`

Run security audit (secrets, licenses, advisories).

```bash
musterbox security audit [OPTIONS]
```

Options:
- `--json` — JSON output
- `--checks <CHECKS>` — Comma-separated checks to run
- `--verbose` — Verbose output

### `musterbox security sbom`

Generate an SBOM.

```bash
musterbox security sbom [OPTIONS]
```

Options:
- `-o, --output <OUTPUT>` — Output path (default: `target/musterbox-sdk-sbom.spdx.json`)
- `-f, --format <FORMAT>` — Format (default: `spdx`)

## Certification

### `musterbox certify`

Run the production certification suite.

```bash
musterbox certify [OPTIONS]
```

Options:
- `--suite <SUITE>` — Suite to execute: `all` or `smoke` (default: `all`)
- `--category <CATEGORY>` — Run a single certification category by name
- `-o, --output <OUTPUT>` — Markdown report output path (default: `reports/certification/CERTIFICATION_REPORT.md`)
- `--json` — Emit the certification summary as JSON on stdout
- `--matrix` — Write the compatibility matrix to `compatibility-matrix.json`
- `--verbose` — Print per-test results
