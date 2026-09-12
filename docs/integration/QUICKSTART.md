# MusterBox SDK — Quickstart

Five-minute setup. See `docs/configuration/CONFIGURATION_GUIDE.md` for the full
configuration reference.

## 1. Create a configuration

```bash
# Interactive (writes ./musterbox-integration/musterbox.toml)
musterbox init

# Non-interactive (CI)
musterbox init --non-interactive --project-name my-game \
  --game-id my-game-001 --environment sandbox
```

The generated `musterbox.toml` contains `schema_version = 1` and a required
`[game]` section (`game_id`, `display_name`, `environment`). Everything else
uses sensible defaults.

For the C ABI (which takes JSON), generate it directly:

```bash
musterbox config generate --json > musterbox-config.json
```

## 2. Rust (Crate)

Pin the exact release for reproducibility:

```toml
[dependencies]
musterbox-sdk = "=1.0.0"
```

Load and validate the config, then drive the SDK lifecycle:

```rust
use musterbox_sdk::{MusterBoxSdk, ShutdownMode, UnvalidatedConfig, ValidationMode};
use musterbox_config::MusterBoxConfig;

let raw: MusterBoxConfig = toml::from_str(&std::fs::read_to_string("musterbox.toml")?)?;
let validated = UnvalidatedConfig::new(raw).validate(ValidationMode::Standard)?;
let sdk = MusterBoxSdk::initialize(validated)?;

sdk.start()?;
sdk.authenticate("player@example.com", "secret")?;   // establish session
sdk.submit_event("game.session_start", b"{...}")?;   // queue event

for event in sdk.poll_events(100) {                  // receive delivered events
    println!("{event:?}");
}

sdk.shutdown(ShutdownMode::Graceful)?;               // flush + close
```

## 3. C / C++ (FFI)

Include `include/musterbox_ffi.h` and link against `libmusterbox_ffi`:

```c
#include "musterbox_ffi.h"
#include <string.h>

int main(void) {
    MusterBoxSdkHandle *sdk = NULL;
    MusterBoxFfiStatus st;

    st = musterbox_create(cfg_json, strlen(cfg_json), &sdk);   /* cfg_json from `musterbox config generate --json` */
    if (st.result != MBX_FFI_OK) return 1;

    musterbox_start(sdk);
    musterbox_authenticate(sdk,
        "{\"identifier\":\"player@example.com\",\"password\":\"secret\"}",
        strlen("{\"identifier\":\"player@example.com\",\"password\":\"secret\"}"),
        NULL);

    const char *et = "game.session_start";
    musterbox_submit_event(sdk, et, strlen(et),
                           (const uint8_t*)"{...}", 5, NULL);

    MusterBoxBuffer events = {0};
    musterbox_poll_events(sdk, 100, &events);        /* free with musterbox_buffer_free */
    musterbox_buffer_free(events);

    musterbox_shutdown(sdk, 0);   /* 0 = Graceful, 1 = Immediate */
    musterbox_destroy(sdk);
    return 0;
}
```

> All strings/buffers returned through `out_*` pointers are freed with
> `musterbox_string_free` / `musterbox_buffer_free`. See
> `docs/integration/C_API_REFERENCE.md` for the full reference.

## 4. Godot 4

See `adapters/godot/docs/QUICKSTART.md`. Copy `addons/musterbox/` into your
project, enable the plugin, and use the `MusterBox` autoload singleton.
`adapters/godot/demo/` is a runnable demo project.

## 5. Unity

See `adapters/unity/Documentation~/QUICKSTART.md`. Install the package
(`com.musterbox.sdk`, UPM), then use the `MusterBox` wrapper around the C ABI.
`adapters/unity/Samples~` contains `BasicIntegration` and `AdvancedIntegration`
samples.

## Next steps

- `docs/integration/SDK_LIFECYCLE.md` — lifecycle and state transitions
- `docs/integration/SESSION_SECURITY_GUIDE.md` — authentication and token refresh
- `docs/integration/OUTBOUND_PIPELINE_GUIDE.md` — batching, flushing, drain
- `examples/rust-headless/` — runnable end-to-end example (offline mock backend)
- `docs/integration/CLI_GUIDE.md` — init, validate, build, package
