# MusterBox Bevy Adapter — Release Notes

## 1.0.0 (2026-08-04)

Initial production release of the `musterbox-bevy` adapter (ADR-091), certified
by the 25C suite. A thin ECS relay between a Bevy application and the certified
MusterBox Rust SDK core; all business logic lives in the core.

### Surface

- `MusterBoxPlugin` — validates caller configuration once via
  `musterbox-config` (or accepts an already-validated config) and registers
  resources, messages and systems on the Bevy `App`.
- `MusterBoxCommands` resource — queue `submit_event`, `authenticate`,
  `refresh_session`, `logout`, `start_wallet_stream`, `stop_wallet_stream`.
  Drained once per `Update` frame into the core's engine-safe entry points;
  one `MusterBoxCommandOutcome` message is emitted per command.
- `MusterBoxEvent` message — SDK events forwarded verbatim from the core,
  bounded to `max_events_per_frame` (default 128) per frame.
- `MusterBoxState` / `MusterBoxSessionResource` — read-only per-frame mirrors
  of the core's `SdkStatus` / `SessionStatus`.
- Systems on `Startup` / `Update` / `Last` schedules with idempotent startup
  and shutdown.

### Engine compatibility

- Bevy **0.19** (`bevy_app`, `bevy_ecs`, `bevy_ecs_macros`), using the 0.19
  message API (`Message`, `MessageWriter`, `MessageReader`, `App::add_message`).
- Rust `1.95.0+` (required by `bevy_ecs` 0.19 MSRV).

### Integrity

- Artifact: `dist/bevy/musterbox-bevy-1.0.0.tar.gz`
- The artifact sha256 is registered in
  `dist/manifests/compatibility-manifest.json` (key
  `bevy/musterbox-bevy-1.0.0.tar.gz`) and
  `dist/checksums/SHA256SUMS` (26 files, verified).
- Gate suite: `cargo test -p musterbox-bevy` (19 tests), workspace suite
  (954 tests incl. adapter, excluding e2e), `cargo clippy -p musterbox-bevy
  --all-targets --all-features`, `cargo fmt --all --check`,
  `scripts/check-sdk-boundaries.sh` (0 errors).

See `docs/bevy/KNOWN_LIMITATIONS.md` for the certified limitations.
