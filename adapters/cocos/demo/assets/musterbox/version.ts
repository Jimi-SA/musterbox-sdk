// version.ts — adapter release version (single source of truth).
//
// Must match `package.json` + the `[Unreleased]` CHANGELOG entry. Kept in its
// own module so `MusterBox.ts` can import it without creating a cycle through
// the public `index.ts` entrypoint.

export const SDK_VERSION = '1.0.0';
