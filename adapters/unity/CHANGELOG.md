# Changelog

## [1.0.0] - 2026-07-30

### Added
- Initial Unity SDK package.
- `MusterBoxSdk` singleton MonoBehaviour with lifecycle (Initialize, Start, Shutdown).
- `MusterBoxClient` high-level client API (Authenticate, Logout, SubmitEvent, PollEvent).
- P/Invoke bindings for all 17 C ABI functions.
- Editor tools: Setup Wizard, Configuration Inspector, Diagnostics Window, Build Processor.
- Sample projects: BasicIntegration, AdvancedIntegration.
- Unity lifecycle integration (pause, resume, quit).
- Thread dispatcher for main-thread callbacks.
- Runtime and Editor test suites.
- Documentation: Quickstart, API Reference, Troubleshooting.
