# MusterBox SDK

**Bridge, not intelligence.**

MusterBox SDK is a cross-engine game SDK that connects games to the MusterBox
platform — identity, telemetry, real-time wallet streams, and secure MPC-backed
purchases. The SDK is a **bridge**: it relays requests, renders native UI, and
surfaces backend results. The MusterBox backend stays authoritative for all
gameplay, financial, and identity truth.

The core is an engine-agnostic Rust workspace with a stable C ABI, plus thin
adapters for each game engine. It is developed independently and exercised
against an isolated staging backend — network-isolated from the production
backend by design.

## About

- **Engine-agnostic core** — one Rust workspace (`crates/`) with a stable C
  ABI (`musterbox-ffi`) that any host can bind to.
- **Native adapter ownership** — engine adapters are thin bridges; business
  logic lives in the core. The Godot adapter's native `SecurePinModal` owns the
  whole secure purchase lifecycle so the game never sees a PIN, session token,
  or transaction internal.
- **Backend authority** — every local result is provisional until the backend
  accepts it. Purchases complete only when the backend says so (MPC signing).
- **No secrets on the client** — the SDK never sees, holds, or signs a wallet
  private key (see ADR-078, ADR-080).
- **Headless-testable** — native smoke tests and full E2E drivers run the real
  flow (env pre-flight, one-time PIN session, server-side verify, lockout)
  against an isolated stack.

## Status

| Component | Status |
|---|---|
| Rust core (`crates/`) | Compiling, tested, clippy-clean |
| C ABI / FFI | Implemented (`musterbox-ffi`, ABI 1.2.0) |
| Godot adapter | Implemented — native extension (auth, events, wallet stream, secure purchase modal) |
| Unity adapter | Implemented — P/Invoke wrapper (`MusterBoxSdk`, events, samples) |
| CLI (`musterbox-cli`) | Implemented (init, login, build, package, doctor, fixtures, testkit, certify, security) |
| Backend integration | Connected to staging backend; isolated from production by design |
| Secure purchase lifecycle | Implemented (see ADR-080) |
| Examples | `reference-game` (full game loop), `rust-headless` (bare-metal SDK lifecycle) |

## Workspace Structure

```
crates/
  musterbox-core        SDK concepts, lifecycle, sessions
  musterbox-protocol    Versioned envelopes, serialization
  musterbox-runtime     Async management, background workers
  musterbox-client      High-level SDK coordination
  musterbox-storage     Local buffering, session persistence
  musterbox-ffi         Stable C ABI, opaque handles
  musterbox-config      Configuration, validation, fingerprinting
  musterbox-testkit     Mock transport, deterministic helpers
  musterbox-cli         Command-line interface
  (plus musterbox-sdk, -event-plane, -transport, -session,
   -diagnostics, -native, -certification, -e2e; godot native
   crate under adapters/godot/rust; xtask)
adapters/
  godot/                Godot 4 adapter (native GDExtension + addon + demo)
  unity/                Unity adapter (P/Invoke wrapper + Samples~/)
examples/
  reference-game/       Runnable sample game (workspace-independent crate)
  rust-headless/        Minimal SDK lifecycle example
  godot-demo/           Godot demo project
  unity-demo/           Unity demo project
docs/                   Architecture, ADRs, integration guides
reports/                Empirical verification + boundary reports
include/                C ABI header (musterbox_ffi.h)
```

## Prerequisites

- Rust via [rustup](https://rustup.rs/)
- For the Godot adapter: Godot Engine 4.2 or later
- Platform support: macOS, Windows, Linux, Android, iOS

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

## Installation

### Rust crate

```toml
[dependencies]
musterbox-sdk = "=1.0.0"
```

### Command-line interface

```bash
cargo install --path crates/musterbox-cli
# or from a release
cargo install musterbox-cli

musterbox version
musterbox init --non-interactive --project-name my-game --game-id my-game-001
musterbox build --target all --release
```

### Godot 4

1. **Build the native extension** (from the workspace root):

   ```bash
   cargo build --release -p musterbox-godot
   ```

   Produces `target/release/libmusterbox_godot.dylib` (or `.so` / `.dll`).

2. **Copy the addon** into your project:

   ```bash
   cp -R adapters/godot/addons/musterbox/ <your-project>/addons/musterbox/
   ```

3. **Place the compiled library** at `res://addons/musterbox/bin/` using the
   platform names declared in `musterbox.gdextension`, e.g. on macOS:

   ```bash
   mkdir -p <your-project>/addons/musterbox/bin
   cp target/release/libmusterbox_godot.dylib \
      <your-project>/addons/musterbox/bin/libmusterbox_godot.macos.release.dylib
   ```

   Adjust `musterbox.gdextension` if you keep libraries elsewhere.

4. **Enable the plugin** — Project → Project Settings → Plugins → enable
   **MusterBox SDK**.

5. **Restart the project**. The `MusterBox` autoload singleton is now
   available.

> **macOS:** if the library fails to load, remove the quarantine attribute:
> `xattr -dr com.apple.quarantine libmusterbox_godot.dylib`. For distribution,
> ad-hoc sign the library: `codesign --force --sign - <lib>`.

### Unity

The Unity adapter wraps the same C ABI through P/Invoke. It ships as a UPM
package (tarball generated by `musterbox package unity`) with sample projects
under `adapters/unity/Samples~/`:

```bash
musterbox package unity --output ./dist/musterbox-unity-1.0.0.tgz
```

Install via Unity Package Manager → Add package from tarball, then drop the
`MusterBoxSdk` component onto a GameObject and call `Initialize`,
`Start`, `Authenticate`, `SubmitEvent`, and `Shutdown`. See
`adapters/unity/Documentation~/` and the `BasicIntegration` sample for a
walkthrough.

## Usage

### Godot

```gdscript
# Autoload: MusterBox (Node)
MusterBox.initialize("res://musterbox.toml")
MusterBox.authenticate("player@example.com", "secret")

# Telemetry
var event_id := MusterBox.submit_event("game.score", '{"score": 100}'.to_utf8_buffer())
var events: Array = MusterBox.poll_events()          # drain backend events each frame

# Real-time wallet balance stream
MusterBox.start_wallet_stream(access_token)
MusterBox.wallet_balance_updated.connect(func(_t): print("balance changed"))

# Secure MPC-backed purchase — the native modal owns the whole flow.
# Returns one final result: {ok, status, data, error, message}
var resp: Dictionary = await MusterBox.request_secure_purchase(
    "gem_pack", 4.99, destination_address, purchase_id, {
        "base_url": api_base_url,
        "access_token": access_token,
        "amount_label": "Amount (USD)",
        "item_name": "Gem Pack",
        "item_desc": "Gems credited to your balance.",
    })
if resp.get("ok"):
    print("purchase completed: ", resp.data.transaction)
else:
    print("purchase failed: ", resp.error, " / ", resp.message)

# Lifecycle
MusterBox.shutdown()
```

Key signals: `event_received`, `session_changed`, `wallet_balance_updated`,
`sdk_error`. See `adapters/godot/docs/QUICKSTART.md` and
`docs/integration/PURCHASE_FLOW_GUIDE.md` for details.

### Rust

```rust
use musterbox_sdk::{MusterBoxSdk, UnvalidatedConfig, ValidationMode};
use musterbox_config::MusterBoxConfig;

let raw: MusterBoxConfig = toml::from_str(&config_toml)?;
let validated = UnvalidatedConfig::new(raw).validate(ValidationMode::Standard)?;
let sdk = MusterBoxSdk::initialize(validated)?;
sdk.start()?;
sdk.submit_event("game.session_start", b"{...}")?;
sdk.shutdown(musterbox_sdk::ShutdownMode::Graceful)?;
```

### C / C++

Link against `libmusterbox_sdk` and include `include/musterbox_ffi.h` — the ABI
is stable and engine-agnostic (see `docs/integration/C_API_REFERENCE.md` and
the FFI crate contract tests).

## Examples

| Example | Description |
|---|---|
| `examples/reference-game` | Runnable sample game: configure, initialize, auth, events, polling loop, wallet stream, purchase preflight, graceful shutdown |
| `examples/rust-headless` | Minimal SDK lifecycle (init → start → events → shutdown) with no engine |
| `examples/godot-demo` | Godot 4 demo scene using the adapter autoload |
| `examples/unity-demo` | Unity demo scene using the adapter package |

Run the headless lifecycle example with:

```bash
cargo run --manifest-path examples/rust-headless/Cargo.toml
```

Run the full reference game (9-milestone empirical verification, writes
`reference-game-execution.jsonl`):

```bash
cargo run --manifest-path examples/reference-game/Cargo.toml
```

## Architecture Decisions

Key decisions are recorded as ADRs in `docs/decisions/` (full index in
`docs/decisions/README.md`):

- **ADR-077** — SDK as Facilitator, Backend as Authority
- **ADR-078** — MPC-Only Wallet Mandate
- **ADR-080** — Native-Owned Secure Purchase Lifecycle
- **ADR-081** — SDK Architecture Boundaries
- **ADR-082** — Production Authentication
- **ADR-084** — Release Packaging and Distribution
- **ADR-085** — General Availability Readiness Certification

## Verification

```bash
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo doc --workspace --no-deps

bash scripts/check-isolation.sh    # boundary checks
bash scripts/verify-workspace.sh   # full verification gate
bash scripts/check-secrets.sh      # secret hygiene
```

## License

MIT OR Apache-2.0
