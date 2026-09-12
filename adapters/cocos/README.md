# @musterbox/cocos

MusterBox SDK — thin Cocos Creator 3.8 adapter over the certified
JS/WebAssembly runtime (`@musterbox/sdk-js` + `@musterbox/sdk-wasm`).

The adapter is a **zero-logic relay** (ADR-090): it marshals calls across the
`window.MusterBoxWeb` facade installed by the MusterBox web build template.
All business logic lives in the certified runtime. See
`docs/cocos/` (INSTALL, QUICKSTART, LIFECYCLE, AUTHENTICATION, EVENTS,
CONFIGURATION, DEPLOYMENT, TROUBLESHOOTING, API_REFERENCE, BEST_PRACTICES,
ARCHITECTURE) for the full guide.

## Package contents

```
package.json                     # @musterbox/cocos
dist/                            # compiled ESM (index, lifecycle, events, ...)
src/                             # canonical sources (sync-copyable)
cc-shim.d.ts                     # engine shim for standalone typechecking
build-templates/web-desktop/     # MusterBox web build template (facade seam)
```

## Install

Cocos Creator compiles only a project's `assets/` directory, so either:

1. **Sync-copy the sources** into `assets/musterbox/` (see
   `adapters/cocos/scripts/sync-demo-lib.sh` in the repository), or
2. **Vendor this package's `dist/`** into `assets/musterbox/`.

Then copy `build-templates/web-desktop/` into your project root so
`window.MusterBoxWeb` is present at runtime, attach the `MusterBox` component
to a persistent node, and drive the lifecycle (see `docs/cocos/QUICKSTART.md`).

## Verification

```bash
bash adapters/cocos/scripts/run-tests.sh   # unit + real-browser integration gate
bash scripts/package-cocos.sh 1.0.0         # rebuild the dist/cocos tarball
```
