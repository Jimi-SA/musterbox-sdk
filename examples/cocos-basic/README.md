# MusterBox Cocos — Basic Sample (`examples/cocos-basic/`)

Demonstrates the full adapter lifecycle: **Initialize → Start → Authenticate →
SubmitEvent → Poll (per-frame event drain) → Logout → Shutdown**.

## What is here

```
examples/cocos-basic/
└── assets/scripts/
    └── MusterBoxBasic.ts    # a Cocos Creator Component driving the adapter
```

This is source only — it is meant to be copied into a real Cocos Creator 3.8.x
project. No business logic lives here; it only drives the adapter surface.

## Adding to a Cocos Creator project

1. Install `@musterbox/cocos` into the project (`npm i @musterbox/cocos`), **or**
   sync-copy the adapter sources into `assets/musterbox/` with the repo's
   `adapters/cocos/scripts/sync-demo-lib.sh` (Cocos Creator compiles only the
   `assets/` directory and cannot resolve npm packages at compile time — see
   `docs/cocos/INSTALL.md`).
2. Copy `assets/scripts/MusterBoxBasic.ts` into your project's `assets/`
   (adjust the `../musterbox/...` import paths if you installed the package
   instead; use `@musterbox/cocos`).
3. Attach `MusterBoxBasic` to a persistent node in a scene, and add the
   **MusterBox web build template** so `window.MusterBoxWeb` (the certified SDK
   facade) is present at runtime — see `docs/cocos/INSTALL.md`.

## Expected console output

```
[MusterBoxBasic] initialized { ... }
[MusterBoxBasic] authenticated          (offline: warn + continue)
[MusterBoxBasic] received N SDK event(s): [ ... ]
[MusterBoxBasic] status: { "state": "running", ... }
[MusterBoxBasic] logged out { "state": "stopped", ... }
```

Offline: `authenticate` rejects with the SDK's typed `MusterBoxError`
(`AUTH_REJECTED` when the backend is unreachable); the sample logs it and
continues to logout/shutdown, exercising the rejection path exactly like
`examples/unreal-basic/`.
