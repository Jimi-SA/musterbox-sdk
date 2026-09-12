// config.ts — config forward seam.
//
// The adapter never validates, defaults, or enriches configuration. It simply
// forwards the Cocos-side config object to the certified runtime, which owns
// validation and fingerprinting (`WasmConfig::validate` → the shared manifest
// validator in `crates/musterbox-config`). `forwardConfig` exists as the single
// greppable seam where config crosses from Cocos into the SDK, and so boundary
// tests can assert the adapter passes configuration through verbatim.

import type { MusterBoxConfig } from './types.js';

export type { MusterBoxConfig };

/**
 * Forward a config object to the SDK untouched.
 *
 * @param config The SDK config shape (see `@musterbox/sdk-ts`). The runtime
 *   validates it (gameId required, credentialStore kind, queue capacities,
 *   refresh threshold range, …); the adapter adds nothing.
 * @returns The same object, unmodified.
 */
export function forwardConfig(config: MusterBoxConfig): MusterBoxConfig {
  return config;
}
