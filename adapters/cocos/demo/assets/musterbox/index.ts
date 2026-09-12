// index.ts — @musterbox/cocos public entrypoint.
//
// Re-exports the adapter surface. Note: importing `MusterBox` (the Cocos
// `Component`) requires the engine `cc` module and is therefore only
// consumable inside a Cocos Creator project (or with the cc-shim). The
// engine-agnostic core (`LifecycleManager`, `EventDispatcher`, bridge, config,
// errors, logging) can be imported directly from their modules in any
// TypeScript/ESM context (see the Node test suite).

export { MusterBoxError, isMusterBoxErrorShape, isMusterBoxError } from './errors';
export type { MusterBoxErrorShape } from './errors';
export { LifecycleManager } from './lifecycle';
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
} from './events';
export type { SdkEventListener } from './events';
export { forwardConfig } from './config';
export { DEFAULT_FACADE_NAME, isFacadeAvailable, getFacadeName, setFacadeName } from './bridge';
export { logInfo, logWarn, logError } from './logging';
export { SDK_VERSION } from './version';
export { MusterBox } from './MusterBox';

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
} from './types';
export type { MusterBoxFacade } from './types';
