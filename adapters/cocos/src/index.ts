// index.ts — @musterbox/cocos public entrypoint.
//
// Re-exports the adapter surface. Note: importing `MusterBox` (the Cocos
// `Component`) requires the engine `cc` module and is therefore only
// consumable inside a Cocos Creator project (or with the cc-shim). The
// engine-agnostic core (`LifecycleManager`, `EventDispatcher`, bridge, config,
// errors, logging) can be imported directly from their modules in any
// TypeScript/ESM context (see the Node test suite).

export { MusterBoxError, isMusterBoxErrorShape, isMusterBoxError } from './errors.js';
export type { MusterBoxErrorShape } from './errors.js';
export { LifecycleManager } from './lifecycle.js';
export {
  EventDispatcher,
  CATCH_ALL,
  getSdkEventTag,
  isCommandProcessed,
  commandPayload,
  isTimerExecuted,
  timerTag,
  toPayload,
  isKnownTag,
} from './events.js';
export type { SdkEventListener } from './events.js';
export { forwardConfig } from './config.js';
export { DEFAULT_FACADE_NAME, isFacadeAvailable, getFacadeName, setFacadeName } from './bridge.js';
export { logInfo, logWarn, logError } from './logging.js';
export { SDK_VERSION } from './version.js';
export { MusterBox } from './MusterBox.js';

export type {
  MusterBoxConfig,
  Environment,
  CredentialStoreKind,
  RuntimeState,
  HealthStatus,
  SessionInfo,
  RuntimeStatus,
  SdkEvent,
  TickResult,
  Diagnostics,
  SubmitResult,
  SessionStatus,
  SdkEventTag,
  LifecycleEventTag,
  SessionEventTag,
  GameplayEventTag,
  CommandProcessedPayload,
  TimerExecutedPayload,
  SdkEventPayload,
} from './types.js';
export type { MusterBoxFacade } from './types.js';
