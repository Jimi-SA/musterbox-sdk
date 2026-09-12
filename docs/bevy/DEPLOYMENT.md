# MusterBox Bevy Adapter — Deployment

## Consumption model

The core crates are workspace-internal (not on crates.io), so games consume the
adapter by **path or git dependency**:

```toml
[dependencies]
musterbox-bevy = { path = "../vendor/musterbox-bevy-1.0.0" }
```

or

```toml
musterbox-bevy = { git = "https://github.com/musterbox/musterbox-sdk", tag = "v1.0.0" }
```

The adapter is `musterbox-bevy` 1.0.0 (Bevy 0.19, Rust ≥ 1.95.0), ABI-aligned
with the SDK core it depends on.

## Distribution artifact

`dist/bevy/musterbox-bevy-1.0.0.tar.gz` (from `scripts/package-bevy.sh`)
contains the complete crate (`Cargo.toml`, `src/`, `tests/`, `examples/`), the
certified `docs/bevy/` guide set, and the `examples/bevy-basic/` sample.

Verify integrity before use:

```console
$ shasum -a 256 -c dist/checksums/SHA256SUMS        # from dist/
```

The `dist/manifests/compatibility-manifest.json` declares the `bevy` engine
entry (`min_version 0.19`, `crate_name musterbox-bevy`) and the artifact hash;
the SBOM (`dist/manifests/sbom.spdx.json`) lists the crate among released
artifacts.

## Production configuration

Point the core at your backend in the `transport` / `websocket` / `auth`
sections and set `environment` to `"production"`:

```json
{
  "schema_version": 1,
  "game": { "game_id": "my-game", "display_name": "My Game", "environment": "production" },
  "transport": { "base_url_override": "https://api.musterbox.com/api/v1" },
  "websocket": { "url_override": "wss://api.musterbox.com/ws", "wallet_url_override": "wss://api.musterbox.com:4444/ws" },
  "sdk": { "shutdown_timeout_ms": 5000 }
}
```

Endpoint and path knowledge lives only in the SDK core — you configure URLs,
the core owns the routes.

## Runtime behavior on release builds

- `cargo build --release` then run the game binary normally; the plugin starts
  the SDK on the first `Startup` pass and shuts it down on `Last`.
- The adapter is single-threaded by design (game-thread relay). The core runs
  its own worker/transport threads internally.
- `tracing` output at `info`/`warn`/`error` covers startup, shutdown, and tick
  failures. Wire a `tracing-subscriber` (e.g. in `main()`) to capture it.

## Versioning and upgrades

- The adapter is version-locked to Bevy 0.19 and the workspace core crates.
- Follow `docs/compatibility/UPGRADE_GUIDE.md` for core upgrades; adapter patch
  releases track core patch releases.
- `git_revision` in the compatibility manifest records the exact commit an
  artifact set was built from.
