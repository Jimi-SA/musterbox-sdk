// MusterBoxBasic.ts — MusterBox Cocos Creator basic sample.
//
// Demonstrates the full adapter lifecycle: Initialize -> Start -> Authenticate
// -> SubmitEvent -> Poll (via the per-frame event drain) -> Logout -> Shutdown.
//
// Copy this file into your Cocos Creator project's `assets/` directory and
// attach it to a persistent node (or self-attach at runtime as in the demo).
// The `@musterbox/cocos` library must be present in the project: either install
// the package and import from '@musterbox/cocos', or sync-copy the adapter
// sources into `assets/musterbox/` (see scripts/sync-demo-lib.sh) and import
// relatively as shown below.

import { _decorator, Component } from 'cc';
import { MusterBox } from '../musterbox/MusterBox';
import type { SdkEvent } from '../musterbox/types';

const { ccclass } = _decorator;

@ccclass('MusterBoxBasic')
export class MusterBoxBasic extends Component {
    private _sdk: MusterBox | null = null;
    private _events: SdkEvent[] = [];

    start(): void {
        this.run().catch((error) => {
            console.error('[MusterBoxBasic] failed:', error instanceof Error ? error.message : String(error));
        });
    }

    private async run(): Promise<void> {
        // 1. Resolve the MusterBox component (attach it to this node if the
        //    editor did not).
        let sdk = this.node.getComponent(MusterBox);
        if (!sdk) {
            sdk = this.node.addComponent(MusterBox);
        }
        this._sdk = sdk;

        if (!sdk.isAvailable) {
            throw new Error('MusterBoxWeb facade missing — use the MusterBox build template');
        }

        // 2. Initialize the certified runtime. Idempotent while alive.
        const status = await sdk.initialize({
            gameId: 'cocos-basic',
            environment: 'sandbox',
        });
        console.log('[MusterBoxBasic] initialized', JSON.stringify(status));

        // 3. Subscribe to SDK events. The adapter drains the runtime outbox
        //    once per frame and forwards each event here (deliveryClass + '*').
        sdk.on('*', (event) => this._events.push(event));

        // 4. Start the runtime (commands accepted).
        sdk.start();

        // 5. Authenticate. Offline, this rejects with a typed MusterBoxError
        //    (e.g. AUTH_REJECTED); the sample logs it and continues so the
        //    rest of the lifecycle is exercised.
        try {
            await sdk.authenticate('player@example.com', 'password');
            console.log('[MusterBoxBasic] authenticated');
        } catch (error) {
            console.warn('[MusterBoxBasic] authenticate rejected:', error);
        }

        // 6. Submit a gameplay event.
        sdk.submitEvent('level_started', { level: 1, score: 0 });

        // 7. Let one frame drain SDK events, then wrap up.
        this.scheduleOnce(() => {
            this.complete();
        }, 0);
    }

    private complete(): void {
        const sdk = this._sdk;
        if (!sdk) return;

        console.log(
            `[MusterBoxBasic] received ${this._events.length} SDK event(s):`,
            JSON.stringify(this._events.map((e) => e.event)),
        );
        console.log('[MusterBoxBasic] status:', JSON.stringify(sdk.getStatus()));

        sdk.logout()
            .then((status) => {
                console.log('[MusterBoxBasic] logged out', JSON.stringify(status));
                sdk.shutdown();
            })
            .catch((error) => {
                console.warn('[MusterBoxBasic] logout rejected:', error);
                sdk.shutdown();
            });
    }
}
