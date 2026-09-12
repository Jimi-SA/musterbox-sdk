// MusterBoxEvents.ts — MusterBox Cocos Creator events sample.
//
// Demonstrates the typed event surface over the runtime's event stream:
// subscribing per delivery class and to '*', decoding the runtime tags with
// the pure narrowers (getSdkEventTag / isKnownTag), and decoding
// `command-processed` echoes and `timer-executed` diagnostics.
//
// The adapter only forwards events losslessly (ADR-090); every decode here is
// a pure shape assertion over the payload the certified runtime emits.
//
// Copy this file into your Cocos Creator project's `assets/` directory and
// attach it to a persistent node. The `@musterbox/cocos` library must be
// present in the project (package install or a sync-copied `assets/musterbox/`
// directory, see scripts/sync-demo-lib.sh).

import { _decorator, Component, Label } from 'cc';
import { MusterBox } from '../musterbox/MusterBox';
import {
    commandPayload,
    getSdkEventTag,
    isCommandProcessed,
    isKnownTag,
    isTimerExecuted,
    timerTag,
    toPayload,
} from '../musterbox/events';
import type { SdkEvent } from '../musterbox/types';

const { ccclass, property } = _decorator;

@ccclass('MusterBoxEvents')
export class MusterBoxEvents extends Component {
    @property(Label)
    eventCountLabel: Label | null = null;

    private _sdk: MusterBox | null = null;
    private _counts: Record<string, number> = {};
    private _lastEvents: string[] = [];

    start(): void {
        this.run().catch((error) => {
            console.error('[MusterBoxEvents] failed:', error instanceof Error ? error.message : String(error));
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

        await sdk.initialize({ gameId: 'cocos-events', environment: 'sandbox' });

        // Subscribe per delivery class and to '*'. The adapter forwards each
        // drained event to its deliveryClass bucket and to '*'.
        sdk.on('critical', (event) => this.onEvent('critical', event));
        sdk.on('operational', (event) => this.onEvent('operational', event));
        sdk.on('diagnostic', (event) => this.onEvent('diagnostic', event));

        sdk.start();

        // 2. Emit a few gameplay events. Each accepted event echoes through
        //    the pipeline as a `command-processed` SdkEvent on the outbox.
        sdk.submitEvent('combat_hit', { target: 'goblin', damage: 4 });
        sdk.submitEvent('quest_progress', { quest: 'q7', step: 2 });
        sdk.submitEvent('inventory_add', { item: 'potion', count: 1 });

        // 3. Show current totals on the HUD.
        this.scheduleOnce(() => this.render(), 0.5);
    }

    private onEvent(stream: string, event: SdkEvent): void {
        const tag = getSdkEventTag(event);
        this._counts[tag] = (this._counts[tag] ?? 0) + 1;

        if (isCommandProcessed(event)) {
            const echo = commandPayload(event);
            // `echo` is the submitted envelope { type, payload, emittedAtMs }.
            const type = echo?.type ?? '?';
            this.push(`${stream} > command-processed: ${type}`);
            return;
        }
        if (isTimerExecuted(event)) {
            this.push(`${stream} > timer-executed: ${timerTag(event) ?? '?'}`);
            return;
        }
        if (isKnownTag(tag)) {
            this.push(`${stream} > ${tag}`);
            return;
        }
        // Forward-compatible tag from a newer runtime — still forwarded.
        this.push(`${stream} > (new) ${tag}`);
    }

    /** Public: submit an ad-hoc gameplay event (e.g. from a UI button). */
    emit(kind: string, payload: unknown): void {
        this._sdk?.submitEvent(kind, payload);
    }

    /**
     * Public: decode the discriminated payload view of a received SdkEvent.
     * `toPayload` returns a typed union — `{ tag: 'command-processed', command }`,
     * `{ tag: 'timer-executed', timerTag }`, or `{ tag }` for plain tags.
     */
    decode(event: SdkEvent): void {
        console.log('[MusterBoxEvents] payload:', JSON.stringify(toPayload(event)));
    }

    private push(line: string): void {
        this._lastEvents.push(line);
        if (this._lastEvents.length > 20) {
            this._lastEvents.shift();
        }
    }

    private render(): void {
        const label = this.eventCountLabel;
        if (label) {
            label.string = JSON.stringify(this._counts);
        }
        console.log('[MusterBoxEvents] totals:', JSON.stringify(this._counts));
    }
}
