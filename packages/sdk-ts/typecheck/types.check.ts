// Type-level test: compiles only when the typed API surface is correct.
// (tsc --noEmit; never executed.)
import {
  MusterBox,
  MusterBoxError,
  setup,
  type MusterBoxConfig,
  type RuntimeStatus,
  type SessionInfo,
  type SdkEvent,
  type TickResult,
  type Diagnostics,
} from '../src/index.js';

const config: MusterBoxConfig = {
  gameId: 'game-1',
  environment: 'sandbox',
  credentialStore: 'localStorage',
  eventQueueCapacity: 1000,
  refreshThresholdPercent: 60,
};

const box: MusterBox = new MusterBox(config);

const status: RuntimeStatus = box.getStatus();
const session: Promise<SessionInfo> = box.authenticate('a@b.c', 'pw');
const events: SdkEvent[] = box.pollEvents(10);
const tick: TickResult = box.tick();
const diag: Diagnostics = box.getDiagnostics();

const err: Error = new MusterBoxError('CODE', 'message');

void status;
void session;
void events;
void tick;
void diag;
void err;

export async function typedSetup(): Promise<MusterBox> {
  return setup({ gameId: 'game-1' });
}
