# Godot Demo

The Godot 4 demo project for the MusterBox SDK ships inside the adapter at
`adapters/godot/demo/`:

- `project.godot` — demo project, main scene `main.tscn`
- `main.gd` — SDK lifecycle UI: initialize, start, session, event submission,
  graceful stop
- `scenes/` — demo scenes

The demo drives the adapter autoload (`adapters/godot/addons/musterbox/`) and
covers:

- SDK initialization from Godot
- Session establishment
- Event submission from gameplay
- Event handling via `event_received`
- Graceful shutdown

## Run

Open `adapters/godot/demo/project.godot` in Godot 4.2+. See
`adapters/godot/README.md` and `adapters/godot/docs/` for adapter status and
setup.

## See also

- `examples/reference-game/` — engine-agnostic Rust verification
- `examples/rust-headless/` — engine-free CLI example
