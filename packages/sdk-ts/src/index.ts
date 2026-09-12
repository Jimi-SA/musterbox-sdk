// @musterbox/sdk-ts — official TypeScript entrypoint.
//
// Thin: re-exports the @musterbox/sdk-js runtime with its bundled declarations
// and adds a single `setup` convenience. No business logic lives here.

export * from '@musterbox/sdk-js';

import { createMusterBox } from '@musterbox/sdk-js';
import type { MusterBox, MusterBoxConfig } from '@musterbox/sdk-js';

/**
 * One-shot convenience: load, initialize and return a typed `MusterBox`.
 *
 * ```ts
 * const box = await setup({ gameId: 'game-1', environment: 'sandbox' });
 * box.start();
 * ```
 */
export function setup(config: MusterBoxConfig): Promise<MusterBox> {
  return createMusterBox(config);
}
