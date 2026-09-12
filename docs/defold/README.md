# MusterBox Defold Adapter

Thin **Lua 5.1 + native-extension** adapter for the MusterBox SDK (ADR-094).
It relays the certified C ABI (23 symbols, ABI 1.2.0) behind an idiomatic
`musterbox.*` API, with an HTML5 path through the certified JS facade
(`window.MusterBoxWeb`, ADR-085/086).

- **Applies to:** Defold 1.x — LuaJIT 2.1 native / vanilla Lua 5.1 HTML5
- **Version:** 1.0.0 (in lockstep with the SDK)
- **Adapter source:** `adapters/defold/`

## Documentation

| Doc | Purpose |
|---|---|
| [ARCHITECTURE.md](ARCHITECTURE.md) | Layering, threading, memory, lifecycle + scheduler, HTML5 posture, platform map |
| [INSTALL.md](INSTALL.md) | Add the extension, stage native libs, verify |
| [QUICKSTART.md](QUICKSTART.md) | First lifecycle in five minutes |
| [API_REFERENCE.md](API_REFERENCE.md) | Complete `musterbox.*` surface, lifecycle, scheduler, error conventions |
| [AUTHENTICATION.md](AUTHENTICATION.md) | Auth/session/refresh/logout flows |
| [EVENTS.md](EVENTS.md) | Event registry, scheduler, drain, verbatim dispatch |
| [CONFIGURATION.md](CONFIGURATION.md) | Config table / JSON fields |
| [PURCHASES.md](PURCHASES.md) | Purchase relays; native-only on HTML5 |
| [DEPLOYMENT.md](DEPLOYMENT.md) | Production wiring, tuning, validation gates, rollout |
| [BEST_PRACTICES.md](BEST_PRACTICES.md) | Lifecycle/events/scheduler/HTML5/shutdown guidance |
| [TROUBLESHOOTING.md](TROUBLESHOOTING.md) | Common failures: config shape, lifecycle guards, web async, polling |
| [PLATFORM_MATRIX.md](PLATFORM_MATRIX.md) | 27D advanced-feature capability matrix across desktop / mobile / HTML5 |
| [LIFECYCLE.md](LIFECYCLE.md) | Adapter state machine, app-event transitions, collection reload / reset |
| [RELEASE_NOTES.md](RELEASE_NOTES.md) | 1.0.0 foundation release |
| [KNOWN_LIMITATIONS.md](KNOWN_LIMITATIONS.md) | Defold-SDK-gated compile, web async + native-only surface, out-of-scope features |

## Related

- Boundary decision: `docs/decisions/ADR-094-defold-adapter-boundary.md`
- Runtime integration: `docs/adrs/ADR-095-defold-runtime-integration.md`
- Advanced runtime services: `docs/adrs/ADR-096-defold-advanced-runtime-services.md`
- Web facade: ADR-085/086; purchase posture: ADR-089
- Samples: `examples/defold-{basic,auth,events,purchases,runtime,gameplay,
  lifecycle,deferred,battery,diagnostics}/`
- Certification: `reports/PROMPT_27A_DEFOLD_FOUNDATION_REPORT.md`,
  `reports/PROMPT_27B_DISCOVERY.md`,
  `reports/PROMPT_27B_RUNTIME_CERTIFICATION_REPORT.md`,
  `reports/PROMPT_27C_PRODUCTION_CERTIFICATION_REPORT.md`,
  `reports/PROMPT_27D_ADVANCED_RUNTIME_CERTIFICATION_REPORT.md`,
  `reports/PROMPT_27E_ECOSYSTEM_CERTIFICATION_REPORT.md`
