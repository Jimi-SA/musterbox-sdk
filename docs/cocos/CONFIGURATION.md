# MusterBox Cocos — Configuration

The adapter's `initialize(config)` forwards your config **verbatim** to the
certified runtime (`forwardConfig` performs no defaults, no validation, no
mutation). The SDK validates the config (ADR-081) and rejects invalid values
with `invalid-config`.

## `MusterBoxConfig`

```ts
{
  gameId: string;                    // required
  environment?: 'local' | 'sandbox' | 'staging' | 'production';
  baseUrl?: string;                  // control-plane override
  authBaseUrl?: string;              // auth/identity override
  credentialStore?: 'memory' | 'localStorage' | 'sessionStorage';
  eventQueueCapacity?: number;
  maxEventSizeBytes?: number;
  requestTimeoutMs?: number;
  shutdownTimeoutMs?: number;
  refreshThresholdPercent?: number;  // 10–95
  clockSkewGraceMs?: number;
  oneClick?: boolean;                // persistent (offline) refresh token
  deviceId?: string;  deviceName?: string;  deviceOs?: string;
  location?: string;
  wsUrl?: string;  wsHeartbeatIntervalMs?: number;  wsMaxReconnectAttempts?: number;
}
```

## Forwarding contract

- `initialize` is **idempotent while alive**: a second call returns the current
  `RuntimeStatus` without re-creating the runtime.
- Config is serialized to JSON at the facade boundary exactly once
  (`JSON.stringify(config)`).
- **No secrets.** The adapter never writes tokens, and config must not contain
  credentials — authentication happens later via `authenticate()`.

## Recommended minimum

```ts
await sdk.initialize({
  gameId: 'com.example.mygame',
  environment: 'production',
});
```

Use `environment: 'sandbox'` during development. In production, prefer the
certified control-plane defaults unless you have a specific override.

## Environment presets

| `environment` | Typical use |
|---|---|
| `local` | Local control-plane development |
| `sandbox` | CI / staging with the sandbox backend |
| `staging` | Pre-release validation |
| `production` | Live games |

## Invalid config

The runtime rejects invalid configuration with a typed `MusterBoxError`
(`code: 'invalid-config'`). Wrap `initialize` accordingly:

```ts
try {
  await sdk.initialize(config);
} catch (error) {
  if (isMusterBoxError(error) && error.code === 'invalid-config') {
    // show a build-config error to the player
  }
}
```

See `examples/cocos-basic/` for a minimal working config.
