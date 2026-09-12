// MusterBox browser integration scenario runner (real SDK, mock backend).
//
// Executes one scenario selected by `?scenario=<name>` against the certified
// WASM runtime through @musterbox/sdk-js. `?backend=<url>` points at the mock
// MusterBox auth backend spun up by scripts/browser-integration.mjs.
//
// Writes one PASS/FAIL line per assertion into #result and sets document.title
// to "PASS" only when every assertion holds.

import { createMusterBox, MusterBoxError } from '@musterbox/sdk-js';

const params = new URLSearchParams(location.search);
const scenario = params.get('scenario') || 'lifecycle';
const backend = params.get('backend') || '';

const lines = [];
const record = (step, ok, detail = '') => {
  lines.push(`${ok ? 'PASS' : 'FAIL'} ${step}${detail ? ` — ${detail}` : ''}`);
};

const config = (overrides = {}) => ({
  gameId: 'it-game',
  environment: 'sandbox',
  credentialStore: 'memory',
  ...(backend ? { authBaseUrl: backend } : {}),
  ...overrides,
});

// Isolate the localStorage-backed scenarios; every other scenario starts clean.
// persist-restored must NOT clear: it verifies the session persisted by the
// persist scenario across the harness reload.
if (scenario !== 'persist-restored') {
  localStorage.clear();
}

const boxOf = async (cfg) => {
  const box = await createMusterBox(cfg);
  return box;
};

const expectRejects = async (label, fn) => {
  try {
    await fn();
    record(label, false, 'expected rejection');
  } catch (error) {
    record(label, error instanceof MusterBoxError && typeof error.code === 'string', `code=${error.code}`);
  }
};

async function run() {
  let box;
  try {
    switch (scenario) {
      case 'lifecycle': {
        // Invalid configuration must be rejected up front.
        await expectRejects('invalid-config', () => createMusterBox({}));

        box = await boxOf(config({ environment: 'local' }));
        record('init', box.getStatus().initialized === true);

        const started = box.start();
        record('start', started.started === true && started.state === 'running');

        const sub = box.submitEvent('smoke', { n: 1 });
        record('submit-event', sub.accepted === true);

        const tick = box.tick();
        record('tick', typeof tick.commands_processed === 'number' && tick.commands_processed >= 1);

        const events = box.pollEvents(10);
        record('poll-events', Array.isArray(events) && events.length >= 1, `events=${events.length}`);
        const keys = events.length ? Object.keys(events[0]).sort().join(',') : '';
        record('event-envelope', keys === 'deliveryClass,emittedAtMs,event', keys);

        const diag = box.getDiagnostics();
        record('diagnostics', diag.sdk_version === '1.0.0' && diag.platform?.runtime === 'browser');

        box.shutdown();
        record('shutdown', true);

        const again = await boxOf(config({ environment: 'local' }));
        record('singleton-released', again.getStatus().initialized === true);
        again.shutdown();
        break;
      }

      case 'auth-success': {
        box = await boxOf(config());
        await box.authenticate('player', 'hunter2');
        record('auth', box.getStatus().authenticated === true);
        box.start();
        box.submitEvent('auth.ready', { via: 'mock' });
        box.tick();
        record('events-after-auth', box.pollEvents().length >= 1);
        box.shutdown();
        break;
      }

      case 'auth-failure': {
        box = await boxOf(config());
        await expectRejects('auth-bad-password', () => box.authenticate('player', 'wrong'));
        record('still-unauthenticated', box.getStatus().authenticated === false);
        box.shutdown();
        break;
      }

      case 'refresh': {
        box = await boxOf(config());
        await box.authenticate('player', 'hunter2');
        await box.refresh();
        record('refresh', box.getStatus().authenticated === true);
        box.shutdown();
        break;
      }

      case 'logout': {
        box = await boxOf(config());
        await box.authenticate('player', 'hunter2');
        record('auth-before-logout', box.getStatus().authenticated === true);
        await box.logout();
        record('logout-cleared', box.getStatus().authenticated === false);
        await expectRejects('refresh-after-logout', () => box.refresh());
        box.shutdown();
        break;
      }

      case 'persist': {
        box = await boxOf(config({ credentialStore: 'localStorage' }));
        await box.authenticate('player', 'hunter2');
        record('persist-auth', box.getStatus().authenticated === true);
        // Do NOT shutdown: the harness reloads this page so the restored
        // session can be verified by the persist-restored scenario.
        break;
      }

      case 'persist-restored': {
        box = await boxOf(config({ credentialStore: 'localStorage' }));
        const raw = localStorage.getItem('musterbox.credentials.v1');
        record(
          'session-restored',
          box.getStatus().authenticated === true,
          raw ? `stored=${raw.slice(0, 120)}` : 'no stored credential',
        );
        box.shutdown();
        break;
      }

      case 'offline': {
        box = await boxOf(config());
        await expectRejects('auth-offline', () => box.authenticate('player', 'hunter2'));
        record('offline-clean', box.getStatus().authenticated === false);
        box.shutdown();
        break;
      }

      case 'recover': {
        box = await boxOf(config());
        await box.authenticate('player', 'hunter2');
        record('recover-auth', box.getStatus().authenticated === true);
        box.shutdown();
        break;
      }

      default:
        record('unknown-scenario', false, scenario);
    }
  } catch (error) {
    record('unhandled', false, String(error?.message ?? error));
  }

  const pre = document.getElementById('result');
  pre.textContent = lines.join('\n');
  const allPass = lines.length > 0 && lines.every((l) => l.startsWith('PASS'));
  document.title = allPass ? 'PASS' : 'FAIL';
  pre.className = allPass ? 'ok' : 'fail';
}

run();
