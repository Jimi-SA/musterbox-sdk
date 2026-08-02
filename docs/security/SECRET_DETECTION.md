# Secret Detection

## Overview

The MusterBox SDK scans its own workspace for accidental secret leaks using `scripts/check-secrets.sh`. The scan runs on every push and pull request to `main` in CI, and locally before committing. It detects well-known secret formats, flags credential-like TODOs, and runs `cargo audit` for dependency advisories.

## How `scripts/check-secrets.sh` Works

The script is a `bash` script with `set -euo pipefail`. It:

1. Selects `rg` when available (falling back to `grep -rn`).
2. Excludes `target/`, `.git/`, lockfiles, and binary artifacts (`*.lock`, `*.pdb`, `*.dll`, `*.so`, `*.dylib`).
3. Scans the repository for each secret pattern using `search_pattern`, which counts matches, prints up to 20 findings per category, and tallies the totals.
4. Scans `TODO`/`FIXME` comments for credential-like wording (`secret`, `key`, `token`, `password`, `credential`, `api_key`, `apikey`, `passwd`).
5. Runs `cargo audit` if installed.
6. Prints a summary and exits non-zero if any potential secrets were found.

```bash
bash scripts/check-secrets.sh
```

## Secret Patterns Scanned

| Category | Pattern |
|---|---|
| Private keys | `-----BEGIN (RSA|EC|OPENSSH|PGP) PRIVATE KEY-----` |
| Stripe keys | `sk-[a-zA-Z0-9]{20,}` |
| GitHub tokens | `ghp_[a-zA-Z0-9]{36,}` |
| JWT tokens | `eyJ...` (three base64url segments) |
| AWS keys | `AKIA[0-9A-Z]{16}` |
| Slack tokens | `xox[abpors]-[a-zA-Z0-9-]{10,}` |

Note that these are signature-based scans, not entropy analysis. They catch committed secrets in known formats but are not a substitute for secret management (see `docs/security/CREDENTIAL_SECURITY.md`).

## CI Integration

The `secrets` job in `.github/workflows/security.yml` runs the scan and the license check on every push and pull request to `main`:

```yaml
secrets:
  name: Secret Detection
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4
    - name: Run secret detection
      run: bash scripts/check-secrets.sh
    - name: Run license check
      run: bash scripts/check-licenses.sh
```

The job fails the build when the script exits non-zero, so a leaked secret blocks the merge.

## Handling Detected Secrets

### Before pushing

1. **Remove the secret from source** — delete the literal value and replace it with a placeholder or an environment reference.
2. **Rotate the secret** — if it ever reached a shared branch, assume it is compromised. Revoke and reissue it (GitHub, AWS, Stripe, etc.).
3. **Purge history** — for sensitive secrets, rewrite git history or use a tool such as `git filter-repo`; for a public repository, treat the secret as burned regardless.
4. **Re-run the scan** to confirm a clean result:

   ```bash
   bash scripts/check-secrets.sh
   ```

### When CI reports a failure

1. Open the failing `secrets` job log and identify the flagged file and line.
2. Determine whether it is a real secret or a false positive (e.g., a test fixture or sample value).
   - Real secret: remove and rotate as above.
   - False positive: refactor the sample to not match the pattern (e.g., split the value), then re-run.
3. Never add the finding to an ignore list without a maintainer review.

### Preventive practices

- Never commit `.env`, `*.pem`, `*.key`, or credential files.
- Store secrets in a secret manager or CI secret store, injected at build time.
- Use `musterbox config` redaction (see `docs/security/REDACTION_POLICY.md`) rather than embedding tokens.
- Run `bash scripts/check-secrets.sh` in a pre-commit hook or local pipeline.

## See Also

- [`DEPENDENCY_POLICY.md`](./DEPENDENCY_POLICY.md)
- [`REDACTION_POLICY.md`](./REDACTION_POLICY.md)
- [`CREDENTIAL_SECURITY.md`](./CREDENTIAL_SECURITY.md)
- Repository root `SECURITY.md`
