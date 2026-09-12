// React browser example — drives the certified wasm runtime from a React app.
//
// React and the example are bundled into dist/app.js by esbuild. The SDK stays
// external (`@musterbox/sdk-js`, `@musterbox/sdk-wasm`) and is resolved at
// runtime by the import map in index.html, so the SDK itself ships unmodified.
import { useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { createMusterBox, MusterBoxError } from '@musterbox/sdk-js';

type Step = { label: string; ok: boolean; detail?: string };

function App() {
  const [steps, setSteps] = useState<Step[]>([{ label: 'loading', ok: true }]);

  useEffect(() => {
    let disposed = false;
    const add = (s: Step) => {
      if (disposed) return;
      setSteps((prev) => {
        const next = [...prev.filter((p) => p.label !== 'loading'), s];
        document.title = next.some((x) => !x.ok) ? 'FAIL' : 'PASS';
        return next;
      });
    };

    (async () => {
      try {
        const sdk = await createMusterBox({ gameId: 'react-smoke', environment: 'local' });
        add({ label: 'create', ok: true });

        await sdk.start();
        add({
          label: 'started',
          ok: sdk.getStatus().state === 'running',
          detail: sdk.getStatus().state,
        });

        await sdk.submitEvent('react:command', { framework: 'react' });
        const tick = await sdk.tick();
        add({ label: 'tick', ok: (tick.commands_processed ?? 0) >= 1 });

        const events = await sdk.pollEvents(10);
        add({ label: 'poll-events', ok: events.length >= 1 });

        const rejected = await sdk.authenticate('react-user', 'wrong').then(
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

    return () => {
      disposed = true;
    };
  }, []);

  return (
    <main>
      <h1>MusterBox SDK — React Browser Example</h1>
      <p>Certified wasm runtime driven from a React app (bundled by esbuild).</p>
      <pre>
        {steps
          .map((s) => `${s.ok ? 'PASS' : 'FAIL'} ${s.label}${s.detail ? ' — ' + s.detail : ''}`)
          .join('\n')}
      </pre>
    </main>
  );
}

const rootEl = document.getElementById('root') as HTMLElement;
createRoot(rootEl).render(<App />);
