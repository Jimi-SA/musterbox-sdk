import { _decorator, Component, director } from 'cc';

// NOTE: with the engine's `inlineEnum` build option (default for release), the
// DirectorEvent *constant* statics (Director.EVENT_AFTER_UPDATE, ...) are not
// reliably present at runtime, while the engine still emits the literal string
// events ('director_after_update', 'director_after_scene_launch'). Use the
// literal event names below instead of the constants.
//
// The library below is the canonical @musterbox/cocos adapter, sync-copied
// into the project by scripts/sync-demo-lib.sh (Cocos Creator compiles only
// `assets/`, and cannot resolve npm packages at compile time).
import { MusterBox } from '../musterbox/MusterBox';
import type { SdkEvent } from '../musterbox/types';

const { ccclass } = _decorator;

/**
 * Cocos Creator demo: drives the certified JS SDK through the MusterBox
 * adapter: initialize -> start -> submit event -> poll events -> shutdown.
 * Signals PASS/FAIL via document.title so scripts/browser-smoke.mjs can assert.
 */
@ccclass('MusterBoxDemo')
export class MusterBoxDemo extends Component {
    private _done = false;

    start(): void {
        this.run().catch((error) => this.fail(error instanceof Error ? error.message : String(error)));
    }

    private async run(): Promise<void> {
        const sdk = this.ensureMusterBox();
        if (!sdk.isAvailable) {
            this.fail('MusterBoxWeb facade unavailable — use the MusterBox build-template');
            return;
        }

        const status = await sdk.initialize({ gameId: 'cocos-demo', environment: 'sandbox' });
        console.log('[MusterBox] initialized', JSON.stringify(status));

        // Events are drained once per frame by MusterBox.update() and forwarded
        // to listeners; the demo consumes them via the dispatcher (a manual
        // pollEvents() in finish() would race the per-frame drain).
        const received: SdkEvent[] = [];
        sdk.on('*', (event) => received.push(event));

        sdk.start();
        sdk.submitEvent('cocos_demo_start', { value: 1 });

        director.once('director_after_update', () => {
            this.finish(sdk, received);
        });
    }

    private finish(sdk: MusterBox, received: SdkEvent[]): void {
        if (this._done) return;
        const status = sdk.getStatus();

        if (status.state === 'running' && received.length > 0) {
            this._done = true;
            this.setTitle('PASS');
            console.log(
                `[MusterBox] PASS status=${JSON.stringify(status)} events=${received.length}`,
            );
        } else {
            this.fail(`status=${JSON.stringify(status)} events=${received.length}`);
        }
        sdk.shutdown();
    }

    private ensureMusterBox(): MusterBox {
        const existing = this.node.getComponent(MusterBox);
        if (existing) return existing;
        return this.node.addComponent(MusterBox);
    }

    private fail(message: string): void {
        if (this._done) return;
        this._done = true;
        console.error('[MusterBox] FAIL: ' + message);
        this.setTitle('FAIL');
    }

    private setTitle(title: string): void {
        if (typeof document !== 'undefined') {
            document.title = title;
        }
    }
}

// Headless-CLI / CI builds do not serialize custom components reliably into the
// scene (the scene deserializer in the build worker has no class registry), so
// the demo attaches itself at runtime instead of relying on a serialized
// component. Cocos executes every project script in the main bundle at startup,
// so this runs exactly once per page. Real projects can still attach
// MusterBoxDemo to a node in the editor; the guard below avoids duplicates.
function ensureDemoRuns(): void {
    const attach = (): void => {
        const scene = director.getScene();
        if (!scene) return;
        const canvas = scene.getChildByName('Canvas');
        if (!canvas) return;
        if (canvas.getComponent(MusterBoxDemo)) return;
        canvas.addComponent(MusterBoxDemo);
    };
    if (director.getScene()) {
        attach();
    } else {
        director.once('director_after_scene_launch', attach);
    }
}

ensureDemoRuns();
