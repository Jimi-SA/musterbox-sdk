# MusterBox Defold — Basic Sample (`examples/defold-basic/`)

Demonstrates the full adapter lifecycle: **create → start → authenticate →
submit_event → per-frame drain → logout → shutdown → destroy**, plus the 27E
developer-tooling surface: `validate_config()` (certified-shape pre-check with
no SDK calls) and `check_abi_compatibility()` (ABI evolution readiness).

## What is here

```
examples/defold-basic/
└── musterbox_basic.script    # a Defold game-object script driving the adapter
```

This is source only — it is meant to be copied into a real Defold project
(see `docs/defold/INSTALL.md`). No business logic lives here; it only drives
the adapter surface.

## Adding to a Defold project

1. Add the adapter as a native extension: copy `adapters/defold/` into your
   project root (the folder with `ext.manifest`, `src/`, `include/`, `lib/`,
   `js/`), **or** add the packaged `musterbox-defold-<version>.zip` contents.
2. Copy `adapters/defold/lua/musterbox.lua` to your project's `main/` folder so
   `require("musterbox")` resolves, and set the required extension fields
   (`game_id`, etc.) in `config` — see `docs/defold/CONFIGURATION.md`.
3. Copy `musterbox_basic.script` into `main/`, create a game object in a
   collection, and attach the script component.

## Expected console output

```
[MusterBoxBasic] sdk-started
[MusterBoxBasic] session: <session-id>          (or "rejected (offline)" when the backend is down)
[MusterBoxBasic] event queued: <event-id>
[MusterBoxBasic] shut down
```

Offline: `authenticate` rejects with the SDK error; the sample logs it and
continues to logout/shutdown, exercising the rejection path exactly like
`examples/unreal-basic/`.
