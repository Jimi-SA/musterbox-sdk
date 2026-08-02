# MusterBox SDK — Quickstart

## Rust (Crate)

Add to your `Cargo.toml`:

```toml
[dependencies]
musterbox-sdk = "1.0"
```

Initialize and run:

```rust
use musterbox_sdk::{MusterBoxSdk, UnvalidatedConfig, ValidationMode};
use musterbox_config::MusterBoxConfig;

let raw: MusterBoxConfig = toml::from_str(&config_toml)?;
let unvalidated = UnvalidatedConfig::new(raw);
let validated = unvalidated.validate(ValidationMode::Standard)?;
let sdk = MusterBoxSdk::initialize(validated)?;
sdk.start()?;
sdk.submit_event("game.session_start", b"{...}")?;
sdk.shutdown(musterbox_sdk::ShutdownMode::Graceful)?;
```

## C / C++ (FFI)

Link against `libmusterbox_sdk` and include the header:

```c
#include "musterbox_sdk.h"

MusterBoxSdkHandle* sdk = musterbox_create(config_json);
musterbox_start(sdk);
musterbox_submit_event(sdk, "game.session_start", "{...}", 5);
musterbox_shutdown(sdk, 0);
musterbox_destroy(sdk);
```
