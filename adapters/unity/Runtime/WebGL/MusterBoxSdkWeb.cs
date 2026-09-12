using System;
using System.Collections.Generic;
using UnityEngine;
using MusterBox.Native;
using MusterBox.Utilities;
using MusterBox.WebGL;

namespace MusterBox
{
    /// <summary>
    /// WebGL runtime facade.
    ///
    /// Mirrors the <see cref="MusterBoxSdk"/> surface but drives the certified
    /// JS SDK through the jslib bridge (<c>musterbox_webgl.jslib</c>) instead
    /// of the C ABI. Because create/authenticate/refresh/logout/flush resolve
    /// asynchronously in the web runtime, their results are queued in the jslib
    /// outbox and drained here from <see cref="Update"/>. All synchronous calls
    /// return the runtime JSON directly, exactly like the native path.
    ///
    /// Compiled for every platform (so game code may reference it freely), but
    /// every operation is a no-op outside a WebGL player build.
    /// Requires the MusterBox WebGL index template
    /// (WebGLTemplates/MusterBox/index.html) so <c>window.MusterBoxWeb</c>
    /// exists before the game initializes the SDK.
    /// </summary>
    public class MusterBoxSdkWeb : MonoBehaviour
    {
        [Serializable]
        private sealed class OutboxEntry
        {
            public string op;
            public bool ok;
            public string value;
            public string code;
            public string error;
        }

        [Serializable]
        private sealed class ErrorShape
        {
            public bool ok;
            public string code;
            public string error;
        }

        private static MusterBoxSdkWeb _instance;

        private bool _ready;
        private bool _started;

        /// <summary>Raised after async initialize() resolves: status JSON.</summary>
        public event Action<string> OnInitialized;

        /// <summary>Raised after async authenticate() resolves: session JSON.</summary>
        public event Action<string> OnAuthenticated;

        /// <summary>Raised for any async operation (refresh/logout/flush) completion.</summary>
        public event Action<string, string> OnOperationResult;

        /// <summary>Raised when the web runtime reports a failure.</summary>
        public event Action<string, SdkError> OnError;

        /// <summary>Raised for every SDK event drained from pollEvents().</summary>
        public event Action<SdkEvent> OnEvent;

        public static MusterBoxSdkWeb Instance
        {
            get
            {
                if (_instance == null)
                {
                    GameObject go = new GameObject("MusterBoxSdkWeb");
                    _instance = go.AddComponent<MusterBoxSdkWeb>();
                    DontDestroyOnLoad(go);
                }
                return _instance;
            }
        }

        /// <summary>True when running in a WebGL player build.</summary>
        public bool IsWeb => MusterBoxWebGlInterop.IsWeb;

        /// <summary>True when the certified SDK facade is present in the page.</summary>
        public bool Available
        {
            get
            {
                try { return IsWeb && MusterBoxWebGlInterop.MusterBoxWeb_Available() == 1; }
                catch { return false; }
            }
        }

        public bool IsReady => _ready;
        public bool IsStarted => _started;

        private void Awake()
        {
            if (_instance != null && _instance != this)
            {
                Destroy(gameObject);
                return;
            }
            _instance = this;
            DontDestroyOnLoad(gameObject);
        }

        /// <summary>Initialize the certified runtime with a config JSON string.</summary>
        public void Initialize(string configJson)
        {
            if (!EnsureWeb()) return;
            byte[] cfg = MusterBoxWebGlInterop.ToUtf8(configJson);
            _ready = false;
            _started = false;
            MusterBoxWebGlInterop.MusterBoxWeb_Create(cfg, cfg.Length);
        }

        public void Start()
        {
            if (!EnsureWeb() || !RequireReady()) return;
            if (SyncError(MusterBoxWebGlInterop.MusterBoxWeb_Start())) return;
            _started = true;
        }

        public void Shutdown()
        {
            if (!EnsureWeb()) return;
            MusterBoxWebGlInterop.MusterBoxWeb_Shutdown();
            _ready = false;
            _started = false;
        }

        public void Authenticate(string identifier, string password)
        {
            if (!EnsureWeb() || !RequireReady()) return;
            byte[] id = MusterBoxWebGlInterop.ToUtf8(identifier);
            byte[] pw = MusterBoxWebGlInterop.ToUtf8(password);
            MusterBoxWebGlInterop.MusterBoxWeb_Authenticate(id, id.Length, pw, pw.Length);
        }

        public void Refresh()
        {
            if (!EnsureWeb() || !RequireReady()) return;
            MusterBoxWebGlInterop.MusterBoxWeb_Refresh();
        }

        public void Logout()
        {
            if (!EnsureWeb() || !RequireReady()) return;
            MusterBoxWebGlInterop.MusterBoxWeb_Logout();
        }

        public void Flush()
        {
            if (!EnsureWeb() || !RequireReady()) return;
            MusterBoxWebGlInterop.MusterBoxWeb_Flush();
        }

        /// <summary>Submit an event. Payload is a UTF-8 JSON byte array.</summary>
        public void SubmitEvent(string eventType, byte[] payload)
        {
            if (!EnsureWeb() || !RequireReady()) return;
            byte[] kind = MusterBoxWebGlInterop.ToUtf8(eventType);
            byte[] pl = payload ?? new byte[0];
            SyncError(MusterBoxWebGlInterop.MusterBoxWeb_SubmitEvent(kind, kind.Length, pl, pl.Length));
        }

        /// <summary>Advance the manual-mode runtime by one tick; returns tick JSON.</summary>
        public string Tick()
        {
            if (!EnsureWeb() || !RequireReady() || !RequireStarted()) return null;
            return TakeString(MusterBoxWebGlInterop.MusterBoxWeb_Tick());
        }

        /// <summary>Poll up to <paramref name="maximum"/> emitted SDK events.</summary>
        public List<SdkEvent> PollEvents(int maximum = 10)
        {
            List<SdkEvent> events = new List<SdkEvent>();
            if (!EnsureWeb() || !RequireReady()) return events;
            string json = TakeString(MusterBoxWebGlInterop.MusterBoxWeb_PollEvents(maximum));
            if (json == null || json.StartsWith("{\"ok\":false", StringComparison.Ordinal)) return events;

            foreach (string raw in SplitJsonArray(json))
            {
                SdkEvent evt = SdkEventParser.Parse(raw);
                if (evt != null) events.Add(evt);
            }
            return events;
        }

        /// <summary>Current runtime status JSON.</summary>
        public string GetStatus()
        {
            if (!EnsureWeb() || !RequireReady()) return null;
            return TakeString(MusterBoxWebGlInterop.MusterBoxWeb_GetStatus());
        }

        /// <summary>Current diagnostics snapshot JSON.</summary>
        public string GetDiagnostics()
        {
            if (!EnsureWeb() || !RequireReady()) return null;
            return TakeString(MusterBoxWebGlInterop.MusterBoxWeb_GetDiagnostics());
        }

        /// <summary>Set document.title (used by browser-smoke to signal PASS/FAIL).</summary>
        public void SetTitle(string title)
        {
            if (!EnsureWeb()) return;
            byte[] t = MusterBoxWebGlInterop.ToUtf8(title);
            MusterBoxWebGlInterop.MusterBoxWeb_SetTitle(t, t.Length);
        }

        private bool EnsureWeb()
        {
            if (MusterBoxWebGlInterop.IsWeb) return true;
            Debug.LogError("[MusterBox] MusterBoxSdkWeb is only valid in a WebGL player build");
            return false;
        }

        private bool RequireReady()
        {
            if (_ready) return true;
            Debug.LogError("[MusterBox] SDK not initialized; await OnInitialized first");
            return false;
        }

        private bool RequireStarted()
        {
            if (_started) return true;
            Debug.LogError("[MusterBox] SDK not started; call Start() first");
            return false;
        }

        private void Update()
        {
            if (_instance != this) return;
            if (!MusterBoxWebGlInterop.IsWeb) return;
            if (!Available) return;

            while (true)
            {
                IntPtr ptr = MusterBoxWebGlInterop.MusterBoxWeb_PollResult();
                if (ptr == IntPtr.Zero) break;

                string json = NativeString.FromUtf8CString(ptr);
                MusterBoxWebGlInterop.MusterBoxWeb_Free(ptr);

                DispatchOutbox(json);
            }
        }

        private void DispatchOutbox(string json)
        {
            if (string.IsNullOrEmpty(json)) return;
            OutboxEntry entry = JsonUtility.FromJson<OutboxEntry>(json);
            if (entry == null) return;

            if (!entry.ok)
            {
                RaiseError(entry.op, entry.error, entry.code);
                return;
            }

            switch (entry.op)
            {
                case "create":
                    _ready = true;
                    OnInitialized?.Invoke(entry.value);
                    break;
                case "authenticate":
                    OnAuthenticated?.Invoke(entry.value);
                    break;
                default:
                    OnOperationResult?.Invoke(entry.op, entry.value);
                    break;
            }
        }

        private void RaiseError(string op, string message, string code)
        {
            SdkError error = new SdkError
            {
                Code = WebErrorCode.FromKebab(code),
                Message = string.IsNullOrEmpty(message) ? "unknown web SDK error" : message,
            };
            OnError?.Invoke(op, error);
            Debug.LogError($"[MusterBox] Web SDK error ({op}): [{error.Code}] {error.Message}");
        }

        /// <summary>
        /// Maps the certified web runtime's kebab-case error codes
        /// (crates/musterbox-wasm/src/error.rs) onto the numeric FFI codes used
        /// by <see cref="SdkError"/>. Session-layer failures map to 20
        /// (SessionError), transport/backend rejections to 30 (ProtocolError);
        /// unknown codes stay 0 so the message is never lost.
        /// </summary>
        private static class WebErrorCode
        {
            public static uint FromKebab(string code)
            {
                switch (code)
                {
                    case "initialization-failed": return 1;
                    case "not-running": return 2;
                    case "already-running": return 3;
                    case "invalid-config": return 4;
                    case "pipeline-full": return 5;
                    case "shutdown-timeout": return 6;
                    case "session-not-authenticated": return 8;
                    case "event-too-large": return 9;
                    case "invalid-event-payload": return 10;
                    case "refresh-failed": return 20;
                    case "transport-failed": return 30;
                    case "backend-rejected": return 30;
                    case "internal": return 99;
                    default: return 0;
                }
            }
        }

        private static string TakeString(IntPtr ptr)
        {
            if (ptr == IntPtr.Zero) return null;
            string json = NativeString.FromUtf8CString(ptr);
            MusterBoxWebGlInterop.MusterBoxWeb_Free(ptr);
            return json;
        }

        private bool SyncError(IntPtr ptr)
        {
            string json = TakeString(ptr);
            if (json == null || !json.StartsWith("{\"ok\":false", StringComparison.Ordinal)) return false;
            ErrorShape err = JsonUtility.FromJson<ErrorShape>(json);
            RaiseError("sync", err != null ? err.error : json, err != null ? err.code : null);
            return true;
        }

        /// <summary>Split a top-level JSON array into its element strings.</summary>
        private static List<string> SplitJsonArray(string json)
        {
            List<string> elements = new List<string>();
            if (string.IsNullOrEmpty(json)) return elements;

            int start = 0;
            int depth = 0;
            bool inString = false;
            bool escaped = false;

            for (int i = 0; i < json.Length; i++)
            {
                char c = json[i];
                if (inString)
                {
                    if (escaped) { escaped = false; continue; }
                    if (c == '\\') { escaped = true; continue; }
                    if (c == '"') inString = false;
                    continue;
                }

                switch (c)
                {
                    case '"': inString = true; break;
                    case '{':
                    case '[':
                        if (depth == 0) start = i;
                        depth++;
                        break;
                    case '}':
                    case ']':
                        depth--;
                        if (depth == 0)
                        {
                            elements.Add(json.Substring(start, i - start + 1));
                        }
                        break;
                    case ',':
                        if (depth == 1)
                        {
                            elements.Add(json.Substring(start, i - start));
                            start = i + 1;
                        }
                        break;
                }
            }
            return elements;
        }

        private void OnApplicationQuit()
        {
            Shutdown();
        }

        private void OnDestroy()
        {
            if (_instance == this)
            {
                Shutdown();
                _instance = null;
            }
        }
    }
}
