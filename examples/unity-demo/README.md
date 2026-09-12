# Unity Demo

The Unity sample projects for the MusterBox SDK ship inside the adapter under
`adapters/unity/Samples~`:

## BasicIntegration

A single-scene, minimal sample (`DemoManager.cs`) covering the core lifecycle:

- SDK initialization (`MusterBoxSdk.Initialize`)
- Session authentication
- Event submission from gameplay
- Event polling and handling
- Graceful shutdown

## AdvancedIntegration

A two-script sample (`SessionManager.cs`, `EventLogger.cs`) covering:

- Session lifecycle management
- Structured event logging
- Poll-driven event handling across the update loop

## Run

1. Install the UPM package `com.musterbox.sdk` (see `docs/unity/` and
   `musterbox package unity`).
2. Import a sample from the Package Manager: **MusterBox > Samples > Basic /
   Advanced Integration**.
3. Provision native plugins via **MusterBox > Native Plugins > Import**.
4. Open the sample scene and press Play.

See `docs/unity/ABI_GUIDE.md` for the C-ABI contract these samples bind to, and
`adapters/unity/README.md` for adapter status.

## See also

- `examples/reference-game/` — engine-agnostic Rust verification
- `examples/rust-headless/` — engine-free CLI example
