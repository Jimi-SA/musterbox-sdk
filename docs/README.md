# MusterBox SDK Documentation

Documentation for the MusterBox cross-engine SDK: architecture, integration,
configuration, protocol, security, operations, and compatibility.

- **SDK overview / quick start:** `../README.md`
- **Release certification evidence:** `../reports/` (Prompt 22-series acceptance
  reports, including the 22F GA audit bundle; Prompt 23-series production WASM
  certification bundle — browser integration, TS certification, engine
  certification, browser validation, sample-app audit, CI audit)

## Section index

| Section | Purpose | Entry points |
|---|---|---|
| [`SDK_BOUNDARIES.md`](SDK_BOUNDARIES.md) | The SDK's network boundary: what talks to the backend and what never does | single-file contract |
| [`architecture/`](architecture/README.md) | Runtime, FFI, session, storage, event journal, outbound pipeline, WebSocket state machine | [SDK_ARCHITECTURE.md](architecture/SDK_ARCHITECTURE.md), [RUNTIME_ARCHITECTURE.md](architecture/RUNTIME_ARCHITECTURE.md), [FFI_ARCHITECTURE.md](architecture/FFI_ARCHITECTURE.md), [EVENT_JOURNAL_LIFECYCLE.md](architecture/EVENT_JOURNAL_LIFECYCLE.md) |
| [`decisions/`](decisions/README.md) | ADR-001–036 and ADR-077–088 (canonical ADR index; new ADRs land here) | [README.md](decisions/README.md) |
| [`adrs/`](adrs/) | ADR-037–076 (historical split: protocol, adapters, certification) | index in `decisions/README.md` |
| [`integration/`](integration/README.md) | Engine/Rust/CLI integration: C ABI reference, runtime API, lifecycle, storage, transport, WebSocket, error codes, quickstart | [QUICKSTART.md](integration/QUICKSTART.md), [C_API_REFERENCE.md](integration/C_API_REFERENCE.md), [RUNTIME_API_GUIDE.md](integration/RUNTIME_API_GUIDE.md), [CLI_COMMANDS.md](integration/CLI_COMMANDS.md) |
| [`operations/`](operations/) | Release, packaging, certification, cross-compilation, SBOM, checksums, storage recovery | [PRODUCTION_READINESS.md](operations/PRODUCTION_READINESS.md), [RELEASE_PROCESS.md](operations/RELEASE_PROCESS.md), [CERTIFICATION_SUITE.md](operations/CERTIFICATION_SUITE.md), [ARTIFACT_VERIFICATION.md](operations/ARTIFACT_VERIFICATION.md) |
| [`compatibility/`](compatibility/README.md) | Compatibility matrix, versioning, runtime modes, upgrade guide, resume protocol, storage schema versioning | [COMPATIBILITY_MATRIX.md](compatibility/COMPATIBILITY_MATRIX.md), [VERSIONING.md](compatibility/VERSIONING.md), [UPGRADE_GUIDE.md](compatibility/UPGRADE_GUIDE.md) |
| [`configuration/`](configuration/) | Config file format, validation, security policy, versioning | [CONFIGURATION_GUIDE.md](configuration/CONFIGURATION_GUIDE.md) |
| [`protocol/`](protocol/) | Protocol architecture, message registry, error codes, identifiers, fingerprints, values, versioning | [PROTOCOL_ARCHITECTURE.md](protocol/PROTOCOL_ARCHITECTURE.md), [PROTOCOL_ERROR_CODES.md](protocol/PROTOCOL_ERROR_CODES.md) |
| [`security/`](security/README.md) | Threat model, redaction, secrets, FFI safety, panic containment, trust models | [REDACTION_POLICY.md](security/REDACTION_POLICY.md), [CREDENTIAL_SECURITY.md](security/CREDENTIAL_SECURITY.md), [FFI_SAFETY.md](security/FFI_SAFETY.md) |
| [`unity/`](unity/) | Unity adapter ABI/P-Invoke details | [ABI_GUIDE.md](unity/ABI_GUIDE.md) |
| [`bevy/`](bevy/ARCHITECTURE.md) | Bevy 0.19 adapter (thin Rust ECS relay over the native SDK, ADR-091/092): architecture, install, quickstart, API reference, lifecycle, purchases, best practices | [ARCHITECTURE.md](bevy/ARCHITECTURE.md), [INSTALL.md](bevy/INSTALL.md), [QUICKSTART.md](bevy/QUICKSTART.md), [API_REFERENCE.md](bevy/API_REFERENCE.md), [PURCHASES.md](bevy/PURCHASES.md), [LIFECYCLE.md](bevy/LIFECYCLE.md), [BEST_PRACTICES.md](bevy/BEST_PRACTICES.md) |
| [`unreal/`](unreal/README.md) | Unreal Engine 5 adapter (thin C-ABI plugin): architecture, install, quickstart, authentication, events, configuration, purchases, Blueprint/C++/plugin guides | [ARCHITECTURE.md](unreal/ARCHITECTURE.md), [INSTALL.md](unreal/INSTALL.md), [QUICKSTART.md](unreal/QUICKSTART.md), [API_REFERENCE.md](unreal/API_REFERENCE.md), [AUTHENTICATION.md](unreal/AUTHENTICATION.md), [EVENTS.md](unreal/EVENTS.md), [CONFIGURATION.md](unreal/CONFIGURATION.md), [PURCHASES.md](unreal/PURCHASES.md), [TROUBLESHOOTING.md](unreal/TROUBLESHOOTING.md) |
| [`defold/`](defold/README.md) | Defold 1.x adapter (thin Lua 5.1 + native-extension relay, ADR-094/095/096): architecture, install, quickstart, authentication, events, configuration, purchases, deployment, best practices, platform matrix, release notes, known limitations | [ARCHITECTURE.md](defold/ARCHITECTURE.md), [INSTALL.md](defold/INSTALL.md), [QUICKSTART.md](defold/QUICKSTART.md), [API_REFERENCE.md](defold/API_REFERENCE.md), [AUTHENTICATION.md](defold/AUTHENTICATION.md), [EVENTS.md](defold/EVENTS.md), [CONFIGURATION.md](defold/CONFIGURATION.md), [PURCHASES.md](defold/PURCHASES.md), [DEPLOYMENT.md](defold/DEPLOYMENT.md), [BEST_PRACTICES.md](defold/BEST_PRACTICES.md), [PLATFORM_MATRIX.md](defold/PLATFORM_MATRIX.md), [RELEASE_NOTES.md](defold/RELEASE_NOTES.md), [KNOWN_LIMITATIONS.md](defold/KNOWN_LIMITATIONS.md) |
| [`wasm/`](wasm/BROWSER_VALIDATION.md) | WebAssembly production certification: browser validation across Chromium/Firefox/WebKit, Godot HTML5 root-cause fixes, engine certification results | [BROWSER_VALIDATION.md](wasm/BROWSER_VALIDATION.md) |
| [`web/`](../packages/sdk-js/README.md) | Certified JS/TS SDK (`@musterbox/sdk-js` + `@musterbox/sdk-wasm` + `@musterbox/sdk-ts`) and the web engine adapters (browser, Godot HTML5, Cocos Creator web, Unity WebGL) | [sdk-js README](../packages/sdk-js/README.md), [WEBGL.md](../adapters/unity/Documentation~/WEBGL.md), [Cocos adapter](../adapters/cocos/README.md) |
| [`development/`](development/README.md) | Developer workflow | [README.md](development/README.md) |

## Where to start

1. **New to the SDK** — read the repository `README.md`, then
   `integration/QUICKSTART.md` for the full lifecycle.
2. **Binding an engine or using the C ABI** — `integration/C_API_REFERENCE.md`
   (23 exported symbols, ABI 1.2.0) and `unity/ABI_GUIDE.md`.
3. **JavaScript/TypeScript (browser + web engines)** — `../packages/sdk-js/README.md`
   (camelCase facade over the certified wasm runtime); Unity WebGL is documented
   in `../adapters/unity/Documentation~/WEBGL.md`, Cocos Creator in
   `../adapters/cocos/README.md`, Godot HTML5 in
   `../adapters/godot/README.md`.
4. **Architecture** — `SDK_BOUNDARIES.md`, `architecture/SDK_ARCHITECTURE.md`.
5. **Decisions** — the ADR chain in `decisions/README.md`; the 1.0 line is
   certified by ADR-085 (GA readiness), ADR-086 (certified JS/TS SDK + web
   adapters), ADR-087 (web/engine certification), ADR-088 (Unreal boundary), and
   ADR-094 (Defold boundary); ABI 1.2.0 session/purchase relays are ADR-089.
6. **Operations / release** — `operations/PRODUCTION_READINESS.md` and
   `operations/RELEASE_PROCESS.md`.
7. **WASM / web certification** — `wasm/BROWSER_VALIDATION.md` and the
   `reports/PROMPT_23C_*` bundle.
8. **Unreal Engine adapter** — `unreal/ARCHITECTURE.md` and the
   `reports/PROMPT_24A_*` bundle.
9. **Defold adapter** — `defold/ARCHITECTURE.md` and the
    `reports/PROMPT_27A_*` bundle (27B runtime certification,
    27C production certification, 27D advanced runtime certification,
    27E ecosystem integration & tooling certification).

## Conventions

- Configuration sections are `[game] [sdk] [auth] [session] [websocket]
  [transport] [events] [diagnostics]` — see `configuration/CONFIGURATION_GUIDE.md`.
- The protocol is two-part (`1.0`); the SDK version is `1.0.0`; the FFI ABI is
  `1.2.0`. Anything that disagrees is a bug (see `compatibility/VERSIONING.md`).
- Public documentation is part of the release contract: docs must match the
  implementation (ADR-085 gate 1).
