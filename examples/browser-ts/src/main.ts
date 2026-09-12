// TypeScript browser example — drives the certified wasm runtime through the
// typed `@musterbox/sdk-ts` package. Compiled to plain ESM by `tsc`; the SDK
// itself is loaded unchanged via import map.
import { setup, MusterBoxError } from '@musterbox/sdk-ts';
import type { SdkEvent } from '@musterbox/sdk-ts';

const result = document.getElementById('result') as HTMLPreElement;
const results: string[] = [];

function pass(label: string, ok: boolean, detail = '') {
  results.push(`${ok ? 'PASS' : 'FAIL'} ${label}${detail ? ' — ' + detail : ''}`);
  result.textContent = results.join('\n');
}

async function main() {
  try {
    const sdk = await setup({ gameId: 'ts-smoke', environment: 'local' });
    pass('setup', true);
    pass('version', /^\d+\.\d+\.\d+$/.test(sdk.version), sdk.version);

    const status0 = sdk.getStatus();
    pass('init-status', status0.state === 'uninitialized', String(status0.state));

    await sdk.init();
    const status1 = sdk.getStatus();
    pass('init-ready', status1.state === 'uninitialized', String(status1.state));

    await sdk.start();
    const status2 = sdk.getStatus();
    pass('started', status2.state === 'running', String(status2.state));

    await sdk.submitEvent('ts:command', { ts: true });
    const tick = await sdk.tick();
    pass('tick', (tick.commands_processed ?? 0) >= 1, JSON.stringify(tick));

    const events = await sdk.pollEvents(10);
    pass(
      'poll-events',
      events.length >= 1 &&
        typeof events[0]!.deliveryClass === 'string' &&
        events[0]!.emittedAtMs > 0,
      JSON.stringify(events),
    );

    const diagnostics = sdk.getDiagnostics();
    pass('diagnostics', typeof diagnostics === 'object');

    const rejected = await sdk
      .authenticate('ts-user', 'wrong')
      .then(
        () => false,
        (err: unknown) => err instanceof MusterBoxError,
      );
    pass('auth-offline-rejected', rejected);

    const stateBeforeShutdown = sdk.getStatus().state;
    await sdk.shutdown();
    pass('shutdown', stateBeforeShutdown === 'running', String(stateBeforeShutdown));
  } catch (err) {
    pass('unhandled', false, String(err));
  }
  document.title = results.some((r) => r.startsWith('FAIL')) ? 'FAIL' : 'PASS';
}

window.addEventListener('error', (e) => pass('unhandled-error', false, e.message));
window.addEventListener('unhandledrejection', (e) => pass('unhandled-rejection', false, String(e.reason)));

void main();
