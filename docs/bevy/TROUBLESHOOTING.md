# MusterBox Bevy Adapter — Troubleshooting

## Build / toolchain

| Symptom | Cause | Fix |
|---|---|---|
| `rust-version 1.95.0` requirement not satisfied | Bevy 0.19 MSRV | `rustup toolchain install 1.95.0` (or newer) |
| `failed to load manifest for workspace member ... bevy` | Path deps resolve from `adapters/bevy` → `../../crates/*` | Keep the crate at `adapters/bevy`; consume via path/git, don't move the crate |
| Clippy MSRV notice | `clippy.toml` (1.85) vs crate `rust-version` (1.95) | Pre-existing workspace notice; not a lint failure |

## Runtime

| Symptom | Cause | Fix |
|---|---|---|
| `MusterBoxStateValue::Failed` at startup | `initialize`/`start` returned a core error | Check `tracing` error line for the `MBX-SDK-###` code; fix the config or backend reachability |
| Commands never produce outcomes | SDK not running (dispatch skips when no handle) | Wait for `MusterBoxStateValue::Running` before queueing; or a system ordering issue |
| No events forwarded | Poll drain bounded to `max_events_per_frame` (128) and the message buffer is double-buffered | Increase the cap in `MusterBoxPluginOptions` if flooding; read messages with `MessageReader`, not the legacy event API |
| `sdk-started` never seen | `musterbox_poll_events` must run before your reader in `Update` | Order your system `.after(musterbox_bevy::systems::musterbox_poll_events)` |
| `authenticate` blocks the frame | Blocking engine-safe call (network round-trip) | Queue it on user input, never per-frame; consider a loading state |
| Events visible only a frame late | Bevy 0.19 message buffer update runs at `First` | Normal double-buffered semantics — read at `Update`; values are one frame old at most |
| Backend down (`localhost:4100`) | No mock server for `local` environment | Start the testkit/e2e backend or point `base_url_override` at a live environment |

## Configuration

| Symptom | Cause | Fix |
|---|---|---|
| `InvalidConfig { message }` | Core validation rejected the config | Read the joined `MBX-CONFIG-###` diagnostics; common: empty `game_id` |
| `schema_version` / `game` missing | Those fields are required (no serde default) | Add them to your JSON/TOML |
| Commands accepted but session never authenticates | Wrong environment / backend URLs | Check `transport`/`websocket`/`auth` overrides against your deployment |

## Message API pitfalls (Bevy 0.19)

Bevy 0.19 removed `EventWriter`/`EventReader`/`Events`/`App::add_event`. Use
`MessageWriter` / `MessageReader` / `Messages` / `App::add_message`:

```rust
fn sys(mut events: MessageReader<MusterBoxEvent>) { for e in events.read() { /* ... */ } }
```

If you copied code from Bevy 0.14/0.15 examples, update the writer/reader
types and `add_event` → `add_message`.

## Still stuck

- Read the SDK's `docs/operations/PRODUCTION_READINESS.md` and
  `docs/integration/` guides — they describe the core behavior the adapter
  relays.
- Open an issue with the `tracing` log lines (codes + tags) and the
  `MusterBoxPluginOptions` in use.
