// errors.ts — typed error surface, mirroring `@musterbox/sdk-js`.
//
// The certified runtime surfaces failures as JSON `{ code, message }` (see
// `crates/musterbox-wasm/src/error.rs`). The JS facade converts those into
// `MusterBoxError` instances with stable, machine-readable `code` values. This
// adapter re-throws the same shape so Cocos code sees the identical error
// contract as every other engine adapter.

export interface MusterBoxErrorShape {
  code: string;
  message: string;
}

/** Stable, machine-readable error raised by the SDK or its adapters. */
export class MusterBoxError extends Error {
  public readonly code: string;

  constructor(code: string, message: string) {
    super(message);
    this.name = 'MusterBoxError';
    this.code = code;
  }
}

/** True when `value` looks like the SDK error shape `{ code, message }`. */
export function isMusterBoxErrorShape(value: unknown): value is MusterBoxErrorShape {
  return (
    value !== null &&
    typeof value === 'object' &&
    typeof (value as MusterBoxErrorShape).code === 'string' &&
    typeof (value as MusterBoxErrorShape).message === 'string'
  );
}

/** True when `value` is a `MusterBoxError` instance. */
export function isMusterBoxError(value: unknown): value is MusterBoxError {
  return value instanceof MusterBoxError;
}
