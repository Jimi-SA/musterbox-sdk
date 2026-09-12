# PROMPT 22F — Document Index

**Date:** 2026-08-03
**Phase:** 1 — Repository Documentation Discovery
**Scope:** Every documentation source in the repository, with purpose, staleness
flags, duplicates, and authority status. Basis for Phases 2–7.

---

## 1. Top-level documents

| File | Purpose | Stale? | Duplicate? | Authoritative? |
|---|---|---|---|---|
| `README.md` | Project overview, install, usage, verification | Cleaned this session (removed fabricated CLI flags, fixed run commands, Godot auth signature) | No | Yes |
| `CHANGELOG.md` | Release history | Verify in Phase 3 (version audit) | No | Yes |
| `CONTRIBUTING.md` | Contribution guidelines | Verify | No | Yes |
| `SECURITY.md` | Security policy / contact | Verify | No | Yes |
| `CODE_OF_CONDUCT.md` | Code of conduct | Verify | No | Yes |
| `LICENSE` | MIT OR Apache-2.0 | No | No | Yes |

## 2. `docs/` root

| File | Purpose | Status |
|---|---|---|
| `SDK_BOUNDARIES.md` | Network boundary rule + enforcement (owner of endpoint knowledge) | Authoritative (22D); note: `docs/README.md` does **not** exist yet (Phase 11) |

## 3. Decision records

### `docs/decisions/` (44 files) — ADR-001..036, ADR-077..084

| Range | Purpose | Status |
|---|---|---|
| ADR-001..036 | Foundation: isolation, architecture, config, protocol, runtime, storage, transport | Authoritative; ADR-023/032 fixed in prior 22F work |
| ADR-077..084 | Post-21.5: facilitator/authority, MPC wallet, secure purchase, boundaries, auth, boundary enforcement, packaging | Authoritative |
| **ADR-085** | **GA Readiness Certification — MISSING (to write in Phase 4)** | Gap |

Numbering: ADR-079 intentionally absent (no decision filed for that number).

### `docs/adrs/` (40 files) — ADR-037..076

| Range | Purpose | Status |
|---|---|---|
| ADR-037..076 | Subsystem: websocket, pipeline, credentials, C ABI, FFI, adapters, testkit, diagnostics, security, versioning, certification | Authoritative; several de-fabricated in prior 22F work (e.g. ADR-032 code fix) |

Note: numbering is split across two directories — `docs/decisions/` (1–36, 77–84)
and `docs/adrs/` (37–76). `docs/decisions/README.md` is the index.

## 4. `docs/architecture/` (14 files)

| File | Purpose | Status |
|---|---|---|
| `README.md` | Index | Authoritative |
| `SDK_ARCHITECTURE.md` | SDK structure | Authoritative |
| `SDK_ARCHITECTURE_CONTRACT.md` | Architecture contract | Authoritative |
| `FFI_ARCHITECTURE.md` | FFI boundary | Authoritative |
| `RUNTIME_ARCHITECTURE.md` / `RUNTIME_LIFECYCLE.md` / `RUNTIME_SUPERVISION.md` | Runtime design | Authoritative |
| `STORAGE_ARCHITECTURE.md` / `STORAGE_RUNTIME_INTEGRATION.md` | Storage design | Authoritative |
| `EVENT_JOURNAL_LIFECYCLE.md` | Journal lifecycle | Authoritative |
| `OUTBOUND_PIPELINE_ARCHITECTURE.md` | Pipeline design | Authoritative |
| `SESSION_LIFECYCLE.md` | Session design | Authoritative |
| `WEBSOCKET_STATE_MACHINE.md` | WS state machine | Authoritative |
| `PROTOCOL_INDEPENDENCE_RULES.md` | Transport/protocol independence | Rewritten in prior 22F work to match real API |

## 5. `docs/compatibility/` (7 files)

| File | Purpose | Status |
|---|---|---|
| `README.md` | Index | Authoritative |
| `COMPATIBILITY_MATRIX.md` | Platform/version matrix | Verify in Phase 3 |
| `VERSIONING.md` | Versioning policy | Verify in Phase 3 |
| `UPGRADE_GUIDE.md` | Upgrade path | Authoritative |
| `RESUME_PROTOCOL.md` / `RUNTIME_MODES.md` / `STORAGE_SCHEMA_VERSIONING.md` | Protocol/runtime/storage compat | Authoritative |

## 6. `docs/configuration/` (4 files)

| File | Purpose | Status |
|---|---|---|
| `CONFIGURATION_GUIDE.md` | Full field reference | **Verified field-by-field** this session vs `musterbox-config` structs/defaults |
| `CONFIGURATION_VERSIONING.md` | Schema versioning | Authoritative |
| `CONFIGURATION_ERROR_CODES.md` | Config error codes | Authoritative (fixed in prior 22F) |
| `CONFIGURATION_SECURITY_POLICY.md` | Secret handling | Authoritative |

## 7. `docs/integration/` (28 files)

| File | Purpose | Status |
|---|---|---|
| `README.md` | Index | Authoritative |
| `QUICKSTART.md` | First-time journey | **Rewritten this session** (config→auth→events→shutdown + Godot/Unity) |
| `SDK_LIFECYCLE.md` | Lifecycle | **Fixed this session** (`Immediate`, real state enum) |
| `CLI_COMMANDS.md` / `CLI_GUIDE.md` | CLI reference + workflow | `CLI_GUIDE` exit codes **fixed this session** |
| `C_API_REFERENCE.md` | C ABI | Authoritative (verified vs `musterbox_ffi.h`) |
| `SESSION_SECURITY_GUIDE.md` | Auth/refresh | Authoritative |
| `OUTBOUND_PIPELINE_GUIDE.md` | Pipeline | Authoritative |
| `STORAGE_API_GUIDE.md` / `STORAGE_CLI_GUIDE.md` | Storage | Authoritative (de-fabricated in prior 22F) |
| `RUNTIME_API_GUIDE.md` | Runtime | Authoritative |
| `TRANSPORT_API_GUIDE.md` | Transport | Authoritative |
| `WEBSOCKET_API_GUIDE.md` | Event plane | Authoritative |
| `PURCHASE_FLOW_GUIDE.md` | MPC purchase | Authoritative |
| Error-code docs (6) | MBX-* code tables | All fixed + verified in prior 22F work |
| `TRANSPORT_SECURITY.md` / `OBSERVABILITY_GUIDE.md` / `DIAGNOSTIC_BUNDLES.md` / `DOCTOR_COMMAND.md` | Tooling | Authoritative |
| `CONTRACT_TESTS.md` / `TESTKIT_GUIDE.md` / `FIXTURE_GENERATION.md` / `FAILURE_SIMULATION.md` | Test tooling | Authoritative |

## 8. `docs/operations/` (11 files)

| File | Purpose | Status |
|---|---|---|
| `RELEASE_PROCESS.md` / `RELEASE_CHECKLIST.md` | Release | Verify in Phase 3 (22E de-fabricated) |
| `PRODUCTION_READINESS.md` / `CERTIFICATION_SUITE.md` | Certification | Authoritative |
| `COMPATIBILITY_MANIFEST.md` / `ARTIFACT_VERIFICATION.md` / `SBOM_GENERATION.md` | Packaging | Authoritative (22E) |
| `CROSS_COMPILATION_GUIDE.md` / `MIRI_VERIFICATION.md` | Build tooling | Authoritative |
| `STORAGE_COMPACTION.md` / `STORAGE_RECOVERY.md` | Storage ops | Authoritative (real CLI verified) |

## 9. `docs/protocol/` (8 files)

| File | Purpose | Status |
|---|---|---|
| `PROTOCOL_ARCHITECTURE.md` | Protocol design | Authoritative |
| `PROTOCOL_VERSIONING.md` | Two-part versioning | Authoritative |
| `PROTOCOL_REGISTRY.md` / `PROTOCOL_ERROR_CODES.md` / `PROTOCOL_FINGERPRINTING.md` / `PROTOCOL_IDENTIFIERS.md` / `PROTOCOL_TIMESTAMPS.md` / `PROTOCOL_VALUES.md` | Protocol details | Authoritative |

## 10. `docs/security/` (17 files)

| File | Purpose | Status |
|---|---|---|
| `README.md` | Index | Authoritative |
| `CREDENTIAL_SECURITY.md` / `SECRET_DETECTION.md` / `REDACTION_POLICY.md` / `RUNTIME_PANIC_CONTAINMENT.md` / `RUNTIME_THREAD_SAFETY.md` / `FFI_SAFETY.md` | Security properties | Authoritative (error codes/corruption policy de-fabricated in prior 22F) |
| `STORAGE_CORRUPTION_POLICY.md` / `STORAGE_DATA_POLICY.md` / `STORAGE_TRUST_MODEL.md` / `WEBSOCKET_TRUST_MODEL.md` / `TRANSPORT_SECURITY.md` / `WALLET_SECURITY_POLICY.md` | Subsystem trust | Authoritative |
| `DEPENDENCY_POLICY.md` / `SBOM.md` / `RELEASE_SIGNING.md` / `FUZZ_TESTING.md` | Supply chain | Authoritative (22E) |

## 11. `docs/unity/` + `docs/development/`

| File | Purpose | Status |
|---|---|---|
| `docs/unity/ABI_GUIDE.md` | Unity ABI contract (250 lines) | Authoritative (22B verified) |
| `docs/development/README.md` | Dev workflow pointer | Thin placeholder; acceptable |

## 12. Adapter documentation

| File | Purpose | Status |
|---|---|---|
| `adapters/godot/README.md` | Adapter overview | Authoritative |
| `adapters/godot/docs/QUICKSTART.md` / `API_REFERENCE.md` / `TROUBLESHOOTING.md` | Godot docs | Verify in Phases 5/6 |
| `adapters/unity/README.md` | Adapter overview | `init --engine unity` **fixed this session** |
| `adapters/unity/Documentation~/QUICKSTART.md` / `API_REFERENCE.md` / `TROUBLESHOOTING.md` | Unity docs | Verify in Phases 5/6 |

## 13. Examples (READMEs)

| File | Purpose | Status |
|---|---|---|
| `examples/rust-headless/README.md` | Headless lifecycle | Authoritative (rewritten in prior 22F) |
| `examples/godot-demo/README.md` | Godot demo | Authoritative (rewritten in prior 22F) |
| `examples/unity-demo/README.md` | Unity demo | Authoritative (rewritten in prior 22F) |
| `examples/configs/*.toml` | Config profiles | Verify against `CONFIGURATION_GUIDE` |
| `examples/config/` | **Empty directory containing only empty `invalid/`** | Hygiene issue → Phase 7 |

## 14. Reports (38 files)

| File | Purpose | Status |
|---|---|---|
| `PROMPT_1`..`PROMPT_18` acceptance reports | Historical phase records | Historical; `PROMPT_8` fixed this session (ShutdownMode) |
| `PROMPT_22A`..`22E` reports (17) | 22-series audit records | Authoritative |
| `PROMPT_22F_DX_CERTIFICATION.md` | 22F Phase 8 deliverable | Just delivered |
| `SDK_DISCOVERY_REPORT_21.5.md`, `SDK_EMPIRICAL_VERIFICATION_REPORT.md`, `BACKEND_*` | Discovery/verification | Historical |
| `certification/` | Certification artifacts | Verify in Phase 12 |

## 15. CI / scripts / tools (documentation-adjacent)

| Item | Purpose | Status |
|---|---|---|
| `.github/workflows/` (6: ci, cross-compile, isolation, miri, release, security) | CI definitions | Verify in Phase 12 |
| `scripts/*.sh` (21) | Verification/packaging/signing gates | Verify in Phase 12 |
| `xtask/` | Workspace tooling | Verify in Phase 12 |

---

## Phase 1 findings

1. **`docs/README.md` missing** — Phase 11 deliverable.
2. **ADR-085 missing** — Phase 4 deliverable.
3. **Empty `examples/config/invalid/`** — dead directory; Phase 7 cleanup.
4. **No `.github` issue/PR templates, CODEOWNERS, or labels** — Phase 9 (open source readiness).
5. No crate-level READMEs (`crates/*/README.md` all absent) — acceptable for GA, note only.
6. All remaining doc groups are single-source; no duplicate guides found between
   `docs/` directories.

**Total docs cataloged:** 176 `docs/**/*.md` + 6 top-level + 3 adapter READMEs +
9 adapter doc files + 3 example READMEs + 38 reports = **235 documentation
artifacts**.
