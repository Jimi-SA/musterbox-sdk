# Game SDK Integration Guide

How an external game (a normal third-party Game registered on MusterBox) uses
the SDK as its only integration point into the platform. Everything here is
**generic** — the SDK does not know the game, and the platform does not store
game-specific state. The game owns its own rules, its own state, and its own
authoritative game server; MusterBox only agrees on *who* is playing, *which*
Match they are in, and *what* the result was.

## 1. Developer experience (end to end)

1. **Register the Game** on MusterBox (platform UI / seed). Produces: `gameId`,
   display name, `supportsDraws`, `matchParticipantRules`.
2. **Create a Game SDK credential** (a developer API key). Produces a
   browser-safe `gameKey` (`x-game-key`, public by design) bound to a
   configured `allowedOrigins`. Keep the raw value out of public source; it is
   public at runtime but scoped per origin.
3. **Install the SDK** into the game project from the published NPM artifact
   (`@musterbox/sdk-js` + `@musterbox/sdk-wasm`). Never depend on cross-repo
   source; consume the packaged build.
4. **Initialize**: `new MusterBox({ gameId, gameKey, environment, ... })`.
5. **Authenticate** the participant with their MusterBox credentials:
   `box.authenticate(identifier, password)` (or an existing SDK session /
   refresh). The SDK holds session state; use `box.getAccessToken()` for the
   short-lived bearer token when calling platform endpoints.
6. **Open the Match context**: `box.openSession({ environment, matchId })`.
   The platform authenticates `gameKey` + bearer token, looks up the generic
   Match + participant, and returns `{ sessionId, token, expiresAt, context }`
   where `context` is `{ tournamentId, matchId, participantId, slot }`. The
   game validates the participant and learns which slot (Player A or B) this
   browser plays.
7. **Run the game**: purely in the game's own project (its engine, its
   authoritative server), using the Match context to verify participants.
8. **Submit the result**: the definitive outcome is decided by the game's own
   authoritative server; because the platform requires *each participant's
   validated session* to file the claim, the game directs each participant's
   browser (already authenticated through the SDK) to call
   `box.submitResult({ environment, matchId, sessionToken, outcome, boardHash? })`
   with `outcome` one of `PLAYER_A_WIN | PLAYER_B_WIN | DRAW`. Draws use the
   generic `supportsDraws` path; the game should locally resolve any
   ambiguous/late position (e.g. by replay or by its own rules) *before*
   submitting a conclusive claim.
9. **Platform reconciliation**: the platform requires both participants'
   claims (`x-game-key` + one-time `x-session-token` + bearer). Only when both
   agree does the Tournament advance. The claim response exposes the generic
   decision (`pending` while waiting for the opponent's claim).
10. **Deploy** the game's client and its game server. Env: `baseUrl`/`authBaseUrl`
    pointing at the platform API, `gameId`, `gameKey`, participant credentials.

## 2. Configuration

```ts
const box = await createMusterBox({
  gameId: 'game-1',
  gameKey: 'mbsk_sandbox_...',     // browser-safe Game SDK credential
  environment: 'sandbox',
  baseUrl: 'https://api.musterbox.com/api/v1', // platform API base
  // authBaseUrl: defaults from environment;
  // credentialStore, oneClick, device*, wsUrl, etc. — see SESSION_SECURITY_GUIDE.md
});
```

`gameKey` is public at runtime but scoped to the Game credential's
`allowedOrigins`. It is stripped before the Rust runtime config is built, so it
never reaches the wasm boundary. `baseUrl` (or `authBaseUrl`) must point at the
platform API so `openSession`/`submitResult` can build
`{base}/game-sdk/{gameId}/sessions|results`.

## 3. Match lifecycle

```ts
const session = await box.openSession({ environment: 'sandbox', matchId: 42 });
// session.context == { tournamentId, matchId, participantId, slot } // 1 | 2
const decision = await box.submitResult({
  environment: 'sandbox',
  matchId: 42,
  sessionToken: session.token,     // one-time, from openSession
  outcome: 'PLAYER_A_WIN',
  boardHash: '...',                // opaque proof, game-defined
});
// decision: { decision: 'pending' | 'game_advance' | ..., matchId, tournamentId, winnerOpponent, reason, claimCount }
```

- Never fabricate `sessionToken`; it is issued by `openSession` and consumed by
  `submitResult`.
- Never submit `outcome` from an unverified position. The game server is the
  authority, not the browser tab.
- Keep the one-time session token out of bundles/logs; it is a session secret.

## 4. Generic only — boundary rules (contract with the platform)

- **No game-specific state on the platform.** No game schema, no game columns,
  no game branches. The platform knows only: Game, developer, GameApiKey,
  GameSdkSession, Match, participant, GameSdkResultClaim, reconciliation,
  tournament progression.
- **No game-specific SDK surface.** Each SDK addition must answer: *"would
  another unrelated game use this?"* — any other game can use the session +
  result-claim flow as-is.
- The game's own engine, its own game server, its own realtime layer, its own
  board/replay/rounds all live in the game project.

## 5. Error contract

`openSession` / `submitResult` throw `MusterBoxError` with stable `code`s:

- `INVALID_CONFIG` — missing `baseUrl`/`authBaseUrl` or `gameKey`.
- `INVALID_ARGUMENT` — malformed options / non-generic outcome vocabulary.
- `session-not-authenticated` (from the runtime) — call `authenticate()` first.
- `NETWORK_ERROR` — transport failure (never mislabelled as INTERNAL).
- The platform's own codes are passed through unchanged (e.g. an
  `x-game-key` rejection or credential error), so upstream failures stay
  distinguishable.

## 6. Borderline: does the game need anything the platform must also do for Game B and Game C?

Add it only if Game C would also need it. Otherwise keep it in the game project.
The point of the Game SDK is that the platform stays game-agnostic and the game
stays platform-agnostic.