// logging.ts — logging bridge.
//
// Maps SDK diagnostics/log output to Cocos logging (`cc.log`, `cc.warn`,
// `cc.error`) when running inside Cocos Creator, falling back to the platform
// console in Node/headless contexts. The adapter adds no log formatting,
// classification, or redaction — it forwards only (ADR-090).

type LogFn = (message?: unknown, ...optionalArgs: unknown[]) => void;

interface EngineLog {
  log?: LogFn;
  warn?: LogFn;
  error?: LogFn;
}

function engine(): EngineLog {
  const global = (typeof globalThis !== 'undefined' ? globalThis : {}) as Record<string, unknown>;
  const cc = global.cc as EngineLog | undefined;
  return cc ?? {};
}

function pick(fn: LogFn | undefined, fallback: LogFn): LogFn {
  return fn ?? fallback;
}

/** Forward an informational SDK message to `cc.log` (or `console.log`). */
export function logInfo(message: string, ...rest: unknown[]): void {
  pick(engine().log, console.log)(message, ...rest);
}

/** Forward a warning to `cc.warn` (or `console.warn`). */
export function logWarn(message: string, ...rest: unknown[]): void {
  pick(engine().warn, console.warn)(message, ...rest);
}

/** Forward an error to `cc.error` (or `console.error`). */
export function logError(message: string, ...rest: unknown[]): void {
  pick(engine().error, console.error)(message, ...rest);
}
