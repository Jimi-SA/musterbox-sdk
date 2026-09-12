// MusterBoxAuth.ts — MusterBox Cocos Creator authentication sample.
//
// Demonstrates the production authentication flow with the typed session
// status projection:
//
//   Authenticate -> watch session events -> restore/refresh on relaunch
//   -> logout.
//
// The certified runtime is the sole authentication client (ADR-082): the
// adapter never sees tokens, performs no credential logic, and only relays
// `authenticate` / `refresh` / `logout` across the facade. This sample uses
// the runtime's `session-*` event tags (via getSdkEventTag) to react to auth
// state changes and `getSessionStatus()` for a typed read-only view.
//
// Copy this file into your Cocos Creator project's `assets/` directory and
// attach it to a persistent node. The `@musterbox/cocos` library must be
// present in the project (package install or a sync-copied `assets/musterbox/`
// directory, see scripts/sync-demo-lib.sh).

import { _decorator, Component, Label } from 'cc';
import { MusterBox } from '../musterbox/MusterBox';
import { getSdkEventTag, isKnownTag, isCommandProcessed } from '../musterbox/events';
import type { SdkEvent, SessionStatus } from '../musterbox/types';

const { ccclass, property } = _decorator;

@ccclass('MusterBoxAuth')
export class MusterBoxAuth extends Component {
    @property(Label)
    statusLabel: Label | null = null;

    private _sdk: MusterBox | null = null;
    private readonly _pending: Array<Promise<void>> = [];

    start(): void {
        this.run().catch((error) => {
            console.error('[MusterBoxAuth] failed:', error instanceof Error ? error.message : String(error));
        });
    }

    private enqueue(task: Promise<void>): void {
        this._pending.push(task);
    }

    private async run(): Promise<void> {
        let sdk = this.node.getComponent(MusterBox);
        if (!sdk) {
            sdk = this.node.addComponent(MusterBox);
        }
        this._sdk = sdk;

        if (!sdk.isAvailable) {
            throw new Error('MusterBoxWeb facade missing — use the MusterBox build template');
        }

        // Watch the runtime's session event stream. Reacting to tags is a
        // presentation concern; the runtime owns the state transitions.
        sdk.on('*', (event) => this.onSdkEvent(event));

        // 1. Initialize the certified runtime (idempotent while alive).
        await sdk.initialize({ gameId: 'cocos-auth', environment: 'sandbox' });
        sdk.start();

        // 2. Restore-session pattern: if a previous session is still
        //    authenticated (e.g. a relaunch), rotate credentials; otherwise
        //    authenticate fresh. `getSessionStatus()` is a typed projection of
        //    the runtime's status — no token handling here.
        const before: SessionStatus = sdk.getSessionStatus();
        if (before.authenticated && before.session) {
            console.log('[MusterBoxAuth] restoring session', before.session.sessionId);
            await this.tryRefresh();
        } else {
            console.log('[MusterBoxAuth] no live session; authenticating');
            await this.tryAuthenticate('player@example.com', 'password');
        }

        // 3. Render the session state for the HUD label.
        this.render(sdk.getSessionStatus());
    }

    private onSdkEvent(event: SdkEvent): void {
        const tag = getSdkEventTag(event);

        // Echoed command payloads carry the submitted envelope; the demo
        // submits an auth-check event so we can show both the tag and the
        // decoded command here.
        if (isCommandProcessed(event)) {
            console.log('[MusterBoxAuth] command echoed');
        }

        if (!isKnownTag(tag)) {
            // Forward-compatible tags from a newer runtime still arrive here.
            console.log('[MusterBoxAuth] unknown tag:', tag);
            return;
        }

        switch (tag) {
            case 'session-opened':
                console.log('[MusterBoxAuth] session opened');
                break;
            case 'session-refreshed':
                console.log('[MusterBoxAuth] session refreshed');
                break;
            case 'session-logout-failed':
                console.warn('[MusterBoxAuth] logout failed on the server');
                break;
            case 'session-closed':
                console.log('[MusterBoxAuth] session closed');
                break;
            default:
                break;
        }
    }

    private async tryAuthenticate(identifier: string, password: string): Promise<void> {
        const sdk = this._sdk;
        if (!sdk) return;
        try {
            const session = await sdk.authenticate(identifier, password);
            console.log('[MusterBoxAuth] authenticated', session.sessionId);
        } catch (error) {
            // Typed MusterBoxError carrying the runtime's stable code (e.g.
            // backend-rejected). Offline, the sandbox backend rejects; the
            // sample records the attempt as a gameplay event through the
            // certified pipeline and continues.
            console.warn('[MusterBoxAuth] authenticate rejected:', error);
            this.submit('auth_attempt_failed', { reason: String(error) });
        }
    }

    private async tryRefresh(): Promise<void> {
        const sdk = this._sdk;
        if (!sdk) return;
        try {
            await sdk.refresh();
            console.log('[MusterBoxAuth] credentials rotated');
        } catch (error) {
            console.warn('[MusterBoxAuth] refresh failed; falling back to login:', error);
            await this.tryAuthenticate('player@example.com', 'password');
        }
    }

    private submit(kind: string, payload: unknown): void {
        this._sdk?.submitEvent(kind, payload);
    }

    /** Public: call from a UI button to log out (graceful, server-revoking). */
    logout(): void {
        const sdk = this._sdk;
        if (!sdk) return;
        this.enqueue(
            sdk
                .logout()
                .then((status) => {
                    console.log('[MusterBoxAuth] logged out', JSON.stringify(status));
                    this.render(sdk.getSessionStatus());
                })
                .catch((error) => {
                    console.warn('[MusterBoxAuth] logout rejected:', error);
                }),
        );
    }

    /** Public: call from a UI button to shut the SDK down (page release). */
    shutdown(): void {
        this._sdk?.shutdown();
    }

    private render(status: SessionStatus): void {
        const label = this.statusLabel;
        if (!label) return;
        const session = status.session;
        label.string = status.authenticated && session
            ? `Authenticated: ${session.sessionId}`
            : 'Signed out';
    }
}
