// MusterBox SDK — browser lifecycle smoke (offline).
//
// Exercises every offline-safe surface of the certified WASM runtime through
// the @musterbox/sdk-js wrapper and renders PASS/FAIL lines into #result.
// The page title is set to "PASS" only when every assertion holds; the smoke
// harness (scripts/browser-smoke.mjs) greps for it.

import { createMusterBox, MusterBoxError } from '@musterbox/sdk-js';

const lines = [];
const consoleLog = [];
const origConsoleError = console.error.bind(console);
console.error = (...args) => {
  consoleLog.push(args.map(String).join(' '));
  origConsoleError(...args);
};
window.addEventListener('error', (e) => {
  consoleLog.push(`window.onerror: ${e.message}`);
});

function record(step, ok, detail = '') {
  lines.push(`${ok ? 'PASS' : 'FAIL'} ${step}${detail ? ` — ${detail}` : ''}`);
}

async function main() {
  let box;
  try {
    box = await createMusterBox({ gameId: 'smoke-game', environment: 'local' });

    record('version', typeof box.version === 'string' && box.version.length > 0);
    record(
      'runtimeVersion',
      /^\d+\.\d+\.\d+$/.test(box.runtimeVersion),
      box.runtimeVersion,
    );

    const status0 = box.getStatus();
    record('init-status', status0.initialized === true, JSON.stringify(status0.state));

    const started = box.start();
    record(
      'start',
      started.started === true && started.state === 'running',
      JSON.stringify(started.state),
    );

    const sub = box.submitEvent('smoke', { n: 1, ok: true });
    record('submit-event', sub.accepted === true);

    const tick = box.tick();
    record(
      'tick',
      typeof tick.commands_processed === 'number' && tick.commands_processed >= 1,
      `commands=${tick.commands_processed}`,
    );

    const events = box.pollEvents(10);
    record(
      'poll-events',
      Array.isArray(events) && events.length >= 1,
      `events=${events.length}`,
    );
    const envelopeKeys = events.length > 0 ? Object.keys(events[0]).sort().join(',') : '';
    record(
      'event-envelope',
      envelopeKeys === 'deliveryClass,emittedAtMs,event',
      envelopeKeys,
    );

    const diag = box.getDiagnostics();
    record(
      'diagnostics',
      diag.sdk_version === '1.0.0' && diag.platform?.runtime === 'browser',
      `sdk=${diag.sdk_version} runtime=${diag.platform?.runtime}`,
    );

    // Negative: no backend is running, so authenticate must reject cleanly
    // with a typed MusterBoxError (proves the error path crosses the ABI).
    let authRejected = false;
    try {
      await box.authenticate('player@example.com', 'hunter2');
    } catch (error) {
      authRejected = error instanceof MusterBoxError && typeof error.code === 'string';
    }
    record('auth-offline-rejected', authRejected);

    box.shutdown();
    record('shutdown', true);
  } catch (error) {
    record('unhandled', false, String(error?.message ?? error));
  }

  const pre = document.getElementById('result');
  const consoleBlock = consoleLog.length > 0 ? `\n\n[console]\n${consoleLog.join('\n')}` : '';
  pre.textContent = lines.join('\n') + consoleBlock;
  const allPass = lines.length > 0 && lines.every((l) => l.startsWith('PASS'));
  document.title = allPass ? 'PASS' : 'FAIL';
  pre.className = allPass ? 'ok' : 'fail';
}

main();
