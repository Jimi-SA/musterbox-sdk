# MusterBox Cocos — Deployment

## Web builds (web-desktop)

The adapter is a browser-Wasm bridge. Deploying a web build:

1. **Build with the MusterBox template.** Cocos Creator → **Project → Build**,
   platform **web-desktop**, template set to the MusterBox build template.
   The template's `index.html` installs `window.MusterBoxWeb` from the
   certified SDK via an import map.
2. **Serve the certified SDK.** The build must serve `@musterbox/sdk-js` and
   `@musterbox/sdk-wasm` at the URLs in the import map — copy
   `packages/sdk-js/` + `packages/sdk-wasm/` next to the build, or point the
   import map at your CDN/embed. These are the certified runtime artifacts
   (`scripts/check-wasm-artifacts.sh` verifies them).
3. **Serve over HTTPS.** Authentication (`authenticate`/`refresh`) and event
   submission require a secure origin and reachable backend. Use the
   `environment` / `baseUrl` config for the matching control plane.
4. **Verify the facade** in the built `index.html`:

   ```bash
   test -s build/web-desktop/index.html
   rg 'MusterBoxWeb'      build/web-desktop/index.html
   rg 'packages/sdk-js'   build/web-desktop/index.html
   ```

## Browser support

The certified runtime is a Wasm ES module; target browsers must support ES
modules + Wasm (all current desktop/mobile browsers). Verified against
**web-desktop**. MiniGame/WeChat-style targets that support ES modules + Wasm
can work, but this release is verified for web-desktop only.

## Publishing the `@musterbox/cocos` package

The adapter ships as `@musterbox/cocos` (self-contained, `cc` import + a
`dist/` with `.d.ts`). The npm tarball contains:

- `dist/` (compiled JS + `.d.ts`),
- `src/` (canonical sync-copyable sources),
- `cc-shim.d.ts`,
- the build template (`demo/build-templates/web-desktop/index.html`).

The release-level `dist/` also carries `dist/checksums/SHA256SUMS` and the
`@musterbox/cocos` entry in the compatibility manifest (with its SHA-256
pinned); verify with `cd dist && shasum -a 256 -c checksums/SHA256SUMS`. The
npm package is **not** resolved by Cocos at compile time — projects either
import from `assets/musterbox/` (sync-copied sources) or vendor the package's
`dist/` output (see `INSTALL.md`).

## Lifecycle on page exit

The component's `onDestroy()` calls `shutdown()` when an active runtime is
left behind, releasing the page-level singleton. For explicit control call
`shutdown()` yourself (see `LIFECYCLE.md`).

## What NOT to deploy

- Never embed backend endpoint literals in the Cocos build — the adapter
  contains none, and the boundary scan
  (`scripts/check-sdk-boundaries.sh` §3b/§4) enforces this.
- Never deploy tokens/credentials in the bundle. The adapter never holds them.
