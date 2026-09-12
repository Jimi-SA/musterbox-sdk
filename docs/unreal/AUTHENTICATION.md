# MusterBox Unreal — Authentication

The Unreal adapter exposes the SDK-owned session surface. Every authentication
operation is a **relay**: the SDK owns credentials, tokens, session state,
refresh orchestration, and server-side revocation (ADR-082). The adapter only
marshals the call to the game thread and forwards the outcome via delegates.
No credential or token material ever crosses the C ABI or exists in Unreal code.

## API surface

| Call | Async? | Completion | Notes |
|---|---|---|---|
| `Authenticate(Identifier, Password)` | Yes | `OnAuthenticated` | Worker thread → game thread. Failure detail via `OnError` + the async node's `Failure` pin. |
| `RefreshSession()` | Yes | `OnSessionRefreshed` | `true` = token refreshed; `false` = expired / nothing to do. |
| `Logout()` | Yes | `OnLogoutComplete` + `OnSessionChanged(false)` | Server-side revocation is a network call; local session is always cleared (SDK semantics). |
| `GetSessionStatus()` | No | returns `FMusterBoxSessionStatus` | Pure projection: `bAuthenticated`, `bHasValidToken`, `GameId`, `SessionId`. **No tokens.** |
| `GetSessionStatusJson()` | No | returns `FString` | Raw `{"authenticated","has_valid_token","game_id","session_id"}`. |

Blueprint async nodes: `Async Authenticate`, `Async Refresh Session`,
`Async Logout` (each with `Success`/`Failure` pins).

## The lifecycle

```
Initialize(config) ──► Start() ──► Authenticate() ──► Running
                                      │
        OnAuthenticated(true) ────────┘  (session id returned)
        OnSessionChanged(true)  ──────► session-authenticated event
        OnEventReceived             ──► "session-authenticated" tag
```

Authentication is asynchronous and never blocks the game thread. Bind the
delegates before calling, or use the async Blueprint nodes.

## Step-by-step

### 1. Bind delegates, then authenticate

```cpp
// C++
MusterBox->OnAuthenticated.AddDynamic(this, &ThisClass::OnAuthenticated);
MusterBox->OnSessionChanged.AddDynamic(this, &ThisClass::OnSessionChanged);
MusterBox->OnError.AddDynamic(this, &ThisClass::OnError);
MusterBox->Authenticate(Identifier, Password);
```

```cpp
void ThisClass::OnAuthenticated(bool bSuccess, const FString& SessionId)
{
    if (bSuccess)
    {
        // SDK session established. The SDK owns all token state.
        UE_LOG(LogTemp, Log, TEXT("Authenticated (session %s)"), *SessionId);
    }
    else
    {
        // Failure detail already broadcast on OnError.
        UE_LOG(LogTemp, Warning, TEXT("Authentication failed"));
    }
}
```

Blueprint: call **Async Authenticate** — `Success` (bSuccess, SessionId) and
`Failure` (FMusterBoxError) pins.

### 2. Session status

```cpp
FMusterBoxSessionStatus Status = MusterBox->GetSessionStatus();
if (Status.bAuthenticated && Status.bHasValidToken) { /* ... */ }
```

`FMusterBoxSessionStatus` carries no token material (ADR-082). The raw JSON is
available via `GetSessionStatusJson()` for tooling/logging.

### 3. Refresh

```cpp
MusterBox->OnSessionRefreshed.AddDynamic(this, &ThisClass::OnSessionRefreshed);
MusterBox->RefreshSession();
```

- `OnSessionRefreshed(true)` — the SDK refreshed the access token.
- `OnSessionRefreshed(false)` — the token expired and **re-authentication is
  required**, or there was nothing to refresh. Either way the SDK decided; the
  adapter only forwards.
- The `session-refreshed` / `session-expired` SDK event tags also raise
  `OnSessionRefreshed`; `session-expired` additionally raises
  `OnSessionChanged(false)`.

### 4. Logout

```cpp
MusterBox->OnLogoutComplete.AddDynamic(this, &ThisClass::OnLogoutComplete);
MusterBox->Logout();
```

Logout is asynchronous (server-side revocation is a network call). Completion is
signaled by `OnLogoutComplete` **and** `OnSessionChanged(false)`. Per SDK
semantics, the local session always ends even if the server-side revocation
fails; failures surface on `OnError` (non-blocking).

## Token expiration flow

The SDK emits a `session-expired` event when the access token expires. The
adapter relays it as:

- `OnSessionRefreshed(false)` — re-authentication required.
- `OnSessionChanged(false)` — session no longer active.

There is no token expiry knowledge in Unreal: the SDK owns the clock and the
refresh policy. Adapters never attempt a retry or automatic re-authenticate
(that would duplicate SDK logic — forbidden by ADR-083).

## Error propagation

Authentication failures surface in two places, consistently:

1. `OnError` — `FMusterBoxError` with the FFI `Code` and `Message` (e.g. code 8
   `SessionNotAuthenticated` for a session-gated call without a session).
2. The async node's `Failure` pin — replays the same real FFI detail (via the
   shared error-capture in `UMusterBoxAsyncActionBase`).

The adapter never classifies errors or fabricates success. Error codes map
one-to-one to the SDK's canonical codes (see `docs/integration/ERROR_CODES.md`
or the SDK protocol error-code reference).

## Boundary guarantees (enforced)

- `scripts/check-sdk-boundaries.sh` asserts the Unreal adapter contains no
  credential storage, no endpoint literals, no HTTP/WS client usage
  (`.cpp/.h` scan; ADR-088).
- Tokens never cross the ABI: the ABI exposes session ids and boolean status
  only (`get_session_status`), never access/refresh tokens (ADR-082).

## See also

- `docs/unreal/CONFIGURATION.md` — session config (`[session]`, timeout,
  refresh policy) owned by the SDK.
- `docs/unreal/EVENTS.md` — the `session-authenticated`, `session-refreshed`,
  `session-expired`, `session-logged-out` event tags.
- `docs/unreal/QUICKSTART.md` — the full lifecycle in one pass.
- `examples/unreal-auth/` — sample project exercising login/logout/refresh.
