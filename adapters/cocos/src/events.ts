// events.ts — EventDispatcher.
//
// Drains the runtime event outbox once per frame and forwards each SDK event
// to a Cocos event target. Events are serde externally-tagged JSON surfaced by
// the runtime as `SdkEvent { deliveryClass, emittedAtMs, event }` (see
// `crates/musterbox-wasm/src/runtime.rs::event_to_json`). The dispatcher keys
// listeners on the SDK-provided `deliveryClass` field plus a `'*'` catch-all
// and forwards each event losslessly — it never inspects or classifies the
// inner payload (ADR-090: no business logic in the adapter).

import type {
  CommandProcessedPayload,
  SdkEvent,
  SdkEventPayload,
  SdkEventTag,
} from './types.js';

export type SdkEventListener = (event: SdkEvent) => void;

export const CATCH_ALL = '*';

export class EventDispatcher {
  private readonly _listeners = new Map<string, Set<SdkEventListener>>();

  /** Subscribe to events for `kind` (a delivery class or `'*'`). Returns unsubscribe. */
  public on(kind: string, listener: SdkEventListener): () => void {
    let set = this._listeners.get(kind);
    if (!set) {
      set = new Set();
      this._listeners.set(kind, set);
    }
    set.add(listener);
    return () => {
      set!.delete(listener);
    };
  }

  /** Remove a listener for `kind`. */
  public off(kind: string, listener: SdkEventListener): void {
    this._listeners.get(kind)?.delete(listener);
  }

  /** Remove all listeners. */
  public clear(): void {
    this._listeners.clear();
  }

  /** Forward a single event to `kind` (delivery class) and `'*'` listeners. */
  public emit(kind: string, event: SdkEvent): void {
    const set = this._listeners.get(kind);
    if (set) {
      // Iterate the live set without snapshotting (no per-event allocation).
      // Deleting a listener during dispatch is safe under Set semantics; the
      // listener is simply not visited if it comes after its own removal.
      for (const listener of set) {
        listener(event);
      }
    }
  }

  /**
   * Poll up to `maximum` events and forward them. Returns the number of
   * events drained. Call once per frame from the Cocos main thread.
   */
  public drain(poll: (maximum: number) => SdkEvent[], maximum = 10): number {
    let count = 0;
    for (const event of poll(maximum)) {
      this.emit(event.deliveryClass, event);
      this.emit(CATCH_ALL, event);
      count += 1;
    }
    return count;
  }
}

// ---------------------------------------------------------------------------
// Pure typed narrowers over the runtime event stream.
//
// These extract and type the payload the certified runtime emits (see
// crates/musterbox-wasm/src/runtime.rs::event_to_json). They perform no
// classification or decision-making — they are shape assertions only
// (ADR-090: no business logic in the adapter).

const PREFIXED_TAGS: ReadonlySet<string> = new Set(['command-processed', 'timer-executed']);

/**
 * Extract the runtime's event tag from an `SdkEvent`. For prefixed payloads
 * (`command-processed:<json>`, `timer-executed:<tag>`) returns the prefix;
 * for plain string tags returns the tag verbatim; for object payloads returns
 * `'command-processed'`.
 */
export function getSdkEventTag(event: SdkEvent): string {
  const value = event.event;
  if (typeof value === 'string') {
    const colon = value.indexOf(':');
    if (colon !== -1 && PREFIXED_TAGS.has(value.slice(0, colon))) {
      return value.slice(0, colon);
    }
    return value;
  }
  if (value !== null && typeof value === 'object' && typeof (value as { type?: unknown }).type === 'string') {
    return 'command-processed';
  }
  return '';
}

/**
 * Payload of a `command-processed` event: either the raw echoed string
 * (`'command-processed:<json>'`) or the parsed envelope `{ type, payload,
 * emittedAtMs }`.
 */
export type CommandProcessedEventValue = CommandProcessedPayload | string;

/** True when the event is a `command-processed` echo of a submitted event. */
export function isCommandProcessed(
  event: SdkEvent,
): event is SdkEvent & { event: CommandProcessedEventValue } {
  const value = event.event;
  if (typeof value === 'string') {
    return value.startsWith('command-processed:');
  }
  return (
    value !== null &&
    typeof value === 'object' &&
    typeof (value as { type?: unknown }).type === 'string'
  );
}

/** Extract the echoed envelope from a `command-processed` event. */
export function commandPayload(event: SdkEvent): CommandProcessedPayload | null {
  if (!isCommandProcessed(event)) return null;
  const value = event.event;
  if (typeof value === 'string') {
    const rest = value.slice('command-processed:'.length);
    try {
      const parsed = JSON.parse(rest) as CommandProcessedPayload;
      return typeof parsed.type === 'string' ? parsed : null;
    } catch {
      return null;
    }
  }
  return value;
}

/** True when the event is a `timer-executed:<tag>` diagnostic event. */
export function isTimerExecuted(
  event: SdkEvent,
): event is SdkEvent & { event: string } {
  return typeof event.event === 'string' && event.event.startsWith('timer-executed:');
}

/** Extract the timer tag from a `timer-executed` event. */
export function timerTag(event: SdkEvent): string | null {
  return isTimerExecuted(event) ? event.event.slice('timer-executed:'.length) : null;
}

/** Build the typed payload view of an `SdkEvent` (tag + decoded payload). */
export function toPayload(event: SdkEvent): SdkEventPayload {
  const tag = getSdkEventTag(event);
  if (tag === 'command-processed') {
    return { tag, command: commandPayload(event) ?? { type: '', payload: null, emittedAtMs: 0 } };
  }
  if (tag === 'timer-executed') {
    return { tag, timerTag: timerTag(event) ?? '' };
  }
  return { tag } as SdkEventPayload;
}

/** True when `tag` is one of the known `SdkEventTag` values. */
export function isKnownTag(tag: string): tag is SdkEventTag {
  return (
    tag === 'sdk-starting' ||
    tag === 'sdk-started' ||
    tag === 'configuration-accepted' ||
    tag === 'sdk-stopping' ||
    tag === 'sdk-stopped' ||
    tag === 'session-opened' ||
    tag === 'session-refreshed' ||
    tag === 'session-closed' ||
    tag === 'session-logout-failed' ||
    tag === 'event-queued' ||
    tag === 'command-processed' ||
    tag === 'timer-executed'
  );
}
