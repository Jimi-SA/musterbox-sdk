# MusterBox Cocos — Quickstart

The shortest path from an empty Cocos Creator project to a live MusterBox
runtime. Install the adapter and build template first (`docs/cocos/INSTALL.md`).

## 1. Add the component

Attach `MusterBox` (from `assets/musterbox/MusterBox`) to a **persistent node**
(the `Canvas`, or a node you never destroy). It is a `Component` that hosts the
lifecycle manager and drains the runtime event outbox once per frame from
`update()`.

For headless/CI builds, scenes cannot serialize custom components, so the demo
self-attaches at runtime (`ensureDemoRuns` in `Demo.ts`) — copy that pattern if
you build from the CLI.

## 2. Drive the lifecycle

```ts
import { _decorator, Component } from 'cc';
import { MusterBox } from './musterbox/MusterBox';

const { ccclass } = _decorator;

@ccclass('MyGame')
export class MyGame extends Component {
    async start() {
        const sdk = this.node.getComponent(MusterBox) ?? this.node.addComponent(MusterBox);
        if (!sdk.isAvailable) {
            throw new Error('MusterBoxWeb facade missing — use the build template');
        }

        // Idempotent while alive. Async (loads the Wasm runtime).
        await sdk.initialize({ gameId: 'my-game', environment: 'sandbox' });

        // Consume SDK events via the dispatcher (drained once per frame).
        sdk.on('*', (event) => {
            console.log('[MB]', event.deliveryClass, event.event);
        });

        sdk.start();                       // sync
        sdk.submitEvent('level_start', { level: 1 }); // sync

        // Authenticate / refresh / logout are async.
        await sdk.authenticate('player@x.com', 'password').catch((e) =>
            console.warn('[MB] offline:', e.code));

        // ... play ...

        await sdk.logout();
        sdk.shutdown();                    // releases the page singleton
    }
}
```

That is the entire surface — the adapter relays to the certified runtime, which
owns all session/queue/transport state.

## 3. What you get

- `initialize` → `RuntimeStatus` (`state: 'running'`, health, env, version).
- `on(kind, listener)` → every `SdkEvent` `{ deliveryClass, emittedAtMs, event }`
  drained per frame; kinds are `'critical' | 'operational' | 'diagnostic'` and
  `'*'` catches all.
- `getStatus()` / `getDiagnostics()` for snapshotting.
- Typed `MusterBoxError` (`code`, `message`) on every failure path.

Full surface: `docs/cocos/API_REFERENCE.md`. Lifecycle semantics:
`docs/cocos/LIFECYCLE.md`. A complete runnable example:
`examples/cocos-basic/`.

## Documentation index

| Doc | Covers |
|---|---|
| `INSTALL.md` | Adapter + build-template install, build, verify |
| `QUICKSTART.md` | First lifecycle |
| `LIFECYCLE.md` | State machine + idempotency |
| `AUTHENTICATION.md` | `authenticate` / `refresh` / `logout`, restore-session, expiry |
| `EVENTS.md` | `SdkEvent` shape, tags, pure narrowers |
| `CONFIGURATION.md` | `MusterBoxConfig` forwarding + presets |
| `DEPLOYMENT.md` | Web builds, serving the certified SDK, publishing |
| `TROUBLESHOOTING.md` | Symptom → cause → fix |
| `API_REFERENCE.md` | Full typed surface |
| `BEST_PRACTICES.md` | Recommended patterns |
