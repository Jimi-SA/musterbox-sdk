using System;
using UnityEngine;

namespace MusterBox.Utilities
{
    /// <summary>
    /// Parses the event JSON emitted by the FFI into the client-facing
    /// <see cref="SdkEvent"/> model.
    ///
    /// The Rust <c>SdkEvent</c> is a serde enum serialized with external tagging,
    /// so every event is an object with exactly one tag key, e.g.
    /// <c>{"Lifecycle":{"state":"event","message":"...","timestamp_ms":123}}</c>.
    /// <see cref="JsonUtility"/> cannot map that shape directly, so this parser
    /// unwraps the tag into <c>SdkEvent.type</c> and the inner object into
    /// <c>SdkEvent.payload</c>.
    /// </summary>
    public static class SdkEventParser
    {
        [Serializable]
        private class RawLifecycle
        {
            public string state;
            public string message;
            public long timestamp_ms;
        }

        [Serializable]
        private class RawSession
        {
            public string kind;
            public string message;
            public long timestamp_ms;
        }

        [Serializable]
        private class RawPipeline
        {
            public string kind;
            public long events_processed;
            public string[] errors;
            public long timestamp_ms;
        }

        [Serializable]
        private class RawSdkEvent
        {
            public RawLifecycle Lifecycle;
            public RawSession Session;
            public RawPipeline Pipeline;
        }

        // Browser-shape event from the certified web runtime (crates/
        // musterbox-wasm/src/runtime.rs event_to_json):
        // {"deliveryClass": "...", "emittedAtMs": 123, "event": ...}
        [Serializable]
        private class RawWebEvent
        {
            public string deliveryClass;
            public long emittedAtMs;
        }

        public static SdkEvent Parse(string json)
        {
            if (string.IsNullOrEmpty(json)) return null;

            RawSdkEvent raw = JsonUtility.FromJson<RawSdkEvent>(json);
            if (raw == null) return null;

            if (raw.Lifecycle != null)
            {
                return new SdkEvent
                {
                    type = "Lifecycle",
                    timestamp_ms = raw.Lifecycle.timestamp_ms,
                    payload = JsonUtility.ToJson(raw.Lifecycle),
                };
            }

            if (raw.Session != null)
            {
                return new SdkEvent
                {
                    type = "Session",
                    timestamp_ms = raw.Session.timestamp_ms,
                    payload = JsonUtility.ToJson(raw.Session),
                };
            }

            if (raw.Pipeline != null)
            {
                return new SdkEvent
                {
                    type = "Pipeline",
                    timestamp_ms = raw.Pipeline.timestamp_ms,
                    payload = JsonUtility.ToJson(raw.Pipeline),
                };
            }

            // Browser-shaped event: carry the numeric emittedAtMs through and
            // keep the raw JSON in payload so no data is lost.
            RawWebEvent web = JsonUtility.FromJson<RawWebEvent>(json);
            if (web != null && web.emittedAtMs > 0)
            {
                return new SdkEvent { type = "Protocol", timestamp_ms = web.emittedAtMs, payload = json };
            }

            // Unknown or protocol-shaped payload: keep the raw JSON so no data is lost.
            return new SdkEvent { type = "Protocol", timestamp_ms = 0, payload = json };
        }
    }
}
