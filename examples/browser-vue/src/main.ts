// Vue 3 browser example — drives the certified wasm runtime from a Vue app.
//
// Vue and the example are bundled into dist/app.js by esbuild. The SDK stays
// external (`@musterbox/sdk-js`, `@musterbox/sdk-wasm`) and is resolved at
// runtime by the import map in index.html, so the SDK itself ships unmodified.
import { createApp, h, reactive } from 'vue';
import { createMusterBox, MusterBoxError } from '@musterbox/sdk-js';

type Step = { label: string; ok: boolean; detail?: string };

const state = reactive<{ steps: Step[] }>({ steps: [{ label: 'loading', ok: true }] });

function add(s: Step) {
  state.steps = [...state.steps.filter((p) => p.label !== 'loading'), s];
  document.title = state.steps.some((x) => !x.ok) ? 'FAIL' : 'PASS';
}

(async () => {
  try {
    const sdk = await createMusterBox({ gameId: 'vue-smoke', environment: 'local' });
    add({ label: 'create', ok: true });

    await sdk.start();
    add({
      label: 'started',
      ok: sdk.getStatus().state === 'running',
      detail: sdk.getStatus().state,
    });

    await sdk.submitEvent('vue:command', { framework: 'vue' });
    const tick = await sdk.tick();
    add({ label: 'tick', ok: (tick.commands_processed ?? 0) >= 1 });

    const events = await sdk.pollEvents(10);
    add({ label: 'poll-events', ok: events.length >= 1 });

    const rejected = await sdk.authenticate('vue-user', 'wrong').then(
      () => false,
      (err: unknown) => err instanceof MusterBoxError,
    );
    add({ label: 'auth-offline-rejected', ok: rejected });

    const stateBeforeShutdown = sdk.getStatus().state;
    await sdk.shutdown();
    add({ label: 'shutdown', ok: stateBeforeShutdown === 'running', detail: stateBeforeShutdown });
  } catch (err) {
    add({ label: 'unhandled', ok: false, detail: String(err) });
  }
})();

const App = {
  setup: () => () =>
    h('main', null, [
      h('h1', null, 'MusterBox SDK — Vue Browser Example'),
      h('p', null, 'Certified wasm runtime driven from a Vue 3 app (bundled by esbuild).'),
      h(
        'pre',
        null,
        state.steps
          .map((s) => `${s.ok ? 'PASS' : 'FAIL'} ${s.label}${s.detail ? ' — ' + s.detail : ''}`)
          .join('\n'),
      ),
    ]),
};

createApp(App).mount('#app');
