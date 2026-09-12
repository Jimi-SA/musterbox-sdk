// MusterBoxPurchases.ts — MusterBox Cocos Creator purchase-boundary sample.
//
// IMPORTANT — certified web boundary:
// The web runtime (`@musterbox/sdk-js` over the frozen 13-function wasm
// surface, ADR-086) has NO purchase API. Purchases
// (purchase_request / purchase_verify / purchase_report) exist only on the
// native C ABI 1.2.0 surface (ADR-089) and are reached from the *native*
// Cocos builds via the native adapters.
//
// The `@musterbox/cocos` adapter is a zero-logic relay (ADR-090): it cannot
// and must not fabricate a purchase API. What it CAN do — and what this sample
// demonstrates — is drive purchase-relevant *gameplay* events through the one
// certified web path: `submitEvent`. When your game ships a native build with a
// native purchase adapter, this same event stream is how the purchase outcome
// reaches the backend.
//
// Copy this file into your Cocos Creator project's `assets/` directory and
// attach it to a persistent node. The `@musterbox/cocos` library must be
// present in the project (package install or a sync-copied `assets/musterbox/`
// directory, see scripts/sync-demo-lib.sh).

import { _decorator, Component, Label } from 'cc';
import { MusterBox } from '../musterbox/MusterBox';
import type { SdkEvent } from '../musterbox/types';

const { ccclass, property } = _decorator;

@ccclass('MusterBoxPurchases')
export class MusterBoxPurchases extends Component {
    @property(Label)
    statusLabel: Label | null = null;

    private _sdk: MusterBox | null = null;

    start(): void {
        this.run().catch((error) => {
            console.error('[MusterBoxPurchases] failed:', error instanceof Error ? error.message : String(error));
        });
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

        await sdk.initialize({ gameId: 'cocos-purchases', environment: 'sandbox' });
        sdk.on('*', (event) => this.onSdkEvent(event));
        sdk.start();

        // Record the shop session start through the certified pipeline.
        this.submit('shop_session_started', { catalog: 'summer' });

        this.setLabel('Shop ready (web build: events only)');
    }

    /**
     * Start an in-app purchase.
     *
     * On the WEB build this records the purchase intent as a gameplay event
     * (the only certified path) and returns `false`. On a NATIVE build,
     * route this to your native purchase adapter (C ABI 1.2.0, ADR-089) and
     * report the outcome here — the web surface intentionally has no
     * purchase API, so the adapter cannot pretend otherwise.
     *
     * @returns true when a native purchase adapter handled the request.
     */
    purchase(itemId: string): boolean {
        const sdk = this._sdk;
        if (!sdk) {
            return false;
        }

        // Report the intent on the web build. This keeps the purchase-relevant
        // telemetry flowing through the certified pipeline even though the
        // actual transaction is native-only.
        sdk.submitEvent('purchase_requested', {
            item: itemId,
            platform: 'web',
            native_only: true,
        });
        this.setLabel(`Purchase requested (native-only): ${itemId}`);
        console.warn(
            '[MusterBoxPurchases] the web runtime has no purchase API (ADR-089);',
            'the request was recorded as a gameplay event.',
            'Use a native build + native purchase adapter for real transactions.',
        );
        return false;
    }

    /** Report a completed purchase (called by your native purchase adapter). */
    reportPurchase(itemId: string, receiptId: string): void {
        this.submit('purchase_completed', {
            item: itemId,
            receipt: receiptId,
            source: 'native-adapter',
        });
        this.setLabel(`Purchase completed (native): ${itemId}`);
    }

    private onSdkEvent(event: SdkEvent): void {
        // All event handling is pure forwarding/decoding; see the
        // `cocos-events` sample for the typed narrowers.
        if (typeof event.event === 'object' && event.event !== null) {
            console.log('[MusterBoxPurchases] event:', JSON.stringify(event.event));
        }
    }

    private submit(kind: string, payload: unknown): void {
        this._sdk?.submitEvent(kind, payload);
    }

    private setLabel(text: string): void {
        if (this.statusLabel) {
            this.statusLabel.string = text;
        }
    }
}
