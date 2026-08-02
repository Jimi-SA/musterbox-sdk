# Fixture Generation Guide

## Overview

Fixture generation creates test data files (configurations, events, sessions, transport payloads) for use in automated tests and manual testing. Fixtures are JSON files that follow the MusterBox SDK data formats.

## Generating Test Configurations

Configuration fixtures are valid `musterbox.toml` structures serialized as JSON. They include game settings, SDK options, transport configuration, and event pipeline settings.

```bash
musterbox testkit generate-fixtures --output ./test-fixtures --fixture-type config --count 3
```

Generated files:
- `test-fixtures/config_1.json`
- `test-fixtures/config_2.json`
- `test-fixtures/config_3.json`

Each fixture has unique `game_id` and `display_name` values for test isolation.

Example output:
```json
{
  "fixture_type": "config",
  "fixture_id": 1,
  "schema_version": 1,
  "game": {
    "game_id": "test-game-1",
    "display_name": "Test Game 1",
    "environment": "sandbox"
  },
  "sdk": {
    "log_level": "debug",
    "offline_buffering": true,
    "event_queue_capacity": 1000,
    "shutdown_timeout_ms": 5000
  },
  "transport": {
    "request_timeout_ms": 10000,
    "connect_timeout_ms": 5000,
    "max_retry_attempts": 3,
    "retry_base_delay_ms": 500,
    "retry_max_delay_ms": 30000
  },
  "events": {
    "batch_size": 25,
    "flush_interval_ms": 1000,
    "max_event_size_bytes": 65536
  }
}
```

## Generating Test Events

Event fixtures are protocol-compliant event messages suitable for testing the event pipeline.

```bash
musterbox testkit generate-fixtures --output ./test-fixtures --fixture-type event --count 5
```

Generated files include protocol envelope, message ID, category, kind, timestamp, sequence number, and an empty payload placeholder. Each event has a unique `message_id` and `sequence` value.

Example output:
```json
{
  "fixture_type": "event",
  "fixture_id": 1,
  "protocol_version": { "major": 1, "minor": 0 },
  "message_id": "evt-00000001",
  "category": "event",
  "kind": "test.event",
  "created_at": "2026-07-30T00:00:00Z",
  "sequence": { "scope": "session", "value": 1 },
  "payload": {}
}
```

## Generating Session Fixtures

Session fixtures contain session state including credentials, expiry, and status. Useful for testing authentication flows and session persistence.

```bash
musterbox testkit generate-fixtures --output ./test-fixtures --fixture-type session --count 2
```

Example output:
```json
{
  "fixture_type": "session",
  "fixture_id": 1,
  "session_id": "sess-0000000000000001",
  "game_id": "test-game-1",
  "created_at": "2026-07-30T00:00:00Z",
  "expires_at": "2026-07-30T01:00:00Z",
  "status": "active",
  "credentials": {
    "token_type": "bearer",
    "scope": ["sandbox"]
  }
}
```

## Using Fixtures in Tests

Fixtures can be loaded in Rust tests:

```rust
use musterbox_testkit::fixtures::load_fixture;

let config = load_fixture::<MusterBoxConfig>("test-fixtures/config_1.json")?;
let sdk = MusterBoxSdk::from_config(config);
```

Or in GDScript tests:

```gdscript
var config_file = FileAccess.open("res://test-fixtures/config_1.json", FileAccess.READ)
var config_data = JSON.parse_string(config_file.get_as_text())
var config = MusterBoxConfigResource.new()
config.game_id = config_data.game.game_id
config.environment = config_data.game.environment
```

## CLI Usage Reference

```
musterbox testkit generate-fixtures [OPTIONS]

Options:
  -o, --output <PATH>       Output directory for fixture files (required)
  -t, --fixture-type <TYPE> Fixture type to generate [default: all]
                            (config, event, session, transport, all)
  -c, --count <N>           Number of fixtures to generate [default: 1]
  --pretty                  Pretty-print JSON output
```

## Customizing Fixture Output

Fixtures are generated with default values suitable for most testing scenarios. To customize the output:

1. Generate fixtures with `musterbox testkit generate-fixtures`
2. Edit the generated JSON files to match your specific test scenario
3. Load the edited fixtures in your tests

For programmatic customization, use the `FixtureGenerator` API:

```rust
use musterbox_testkit::fixtures::FixtureGenerator;

let mut gen = FixtureGenerator::new();
gen.set_count(10);
gen.set_pretty(true);
gen.set_custom_field("game.environment", "staging");
let fixtures = gen.generate("config")?;
```
