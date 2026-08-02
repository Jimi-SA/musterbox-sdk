# Godot Adapter

MusterBox SDK integration for Godot 4.

## Files

```
addons/musterbox/          — Plugin files (copy to your project)
  ├── plugin.cfg           — Plugin metadata
  ├── musterbox.gdextension — GDExtension library bindings
  ├── musterbox.gd         — Autoload singleton script
  └── icons/               — Plugin icons
demo/                      — Demo project
  ├── project.godot        — Demo project configuration
  ├── main.gd              — Demo UI script
  └── scenes/main.tscn     — Demo scene
tests/                     — Test scripts
docs/                      — Documentation
  ├── QUICKSTART.md        — Getting started guide
  ├── API_REFERENCE.md     — Complete API documentation
  └── TROUBLESHOOTING.md   — Common issues and solutions
rust/                      — Rust GDExtension crate
```

## Usage

1. Build the Rust crate in `rust/`
2. Copy `addons/musterbox/` to your Godot project's `addons/` directory
3. Enable the plugin in Project Settings → Plugins
4. Use the `MusterBox` autoload singleton in your scripts

See [docs/QUICKSTART.md](docs/QUICKSTART.md) to get started.
