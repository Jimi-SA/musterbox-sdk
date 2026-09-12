using System;
using UnityEngine;
using MusterBox.Native;
using MusterBox.Utilities;

namespace MusterBox
{
    public class MusterBoxSdk : MonoBehaviour
    {
        private static MusterBoxSdk _instance;
        private IntPtr _handle;
        private bool _isInitialized;

        public static MusterBoxSdk Instance
        {
            get
            {
                if (_instance == null)
                {
                    GameObject go = new GameObject("MusterBoxSdk");
                    _instance = go.AddComponent<MusterBoxSdk>();
                    DontDestroyOnLoad(go);
                }
                return _instance;
            }
        }

        public event Action<SdkEvent> OnEvent;
        public event Action<SdkError> OnError;

        public bool IsInitialized => _isInitialized;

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

        /// <summary>Reports a clean, self-contained environment-integrity check.</summary>
        public static bool CheckEnvironmentIntegrity(out string json)
        {
            MusterBoxFfiStatus status = NativeBindings.musterbox_check_environment_integrity(out MusterBoxBuffer buffer);
            bool ok = status.Result == MusterBoxFfiResult.Ok;
            if (status.ErrorMessage != IntPtr.Zero)
            {
                NativeBindings.musterbox_string_free(new MusterBoxString { Data = status.ErrorMessage, Length = UIntPtr.Zero });
            }
            json = ok && buffer.Data != IntPtr.Zero
                ? NativeString.FromUtf8(buffer.Data, (int)buffer.Length.ToUInt64())
                : null;
            if (buffer.Data != IntPtr.Zero)
            {
                NativeBindings.musterbox_buffer_free(buffer);
            }
            return ok;
        }

        private static bool IsOk(MusterBoxFfiStatus status)
        {
            return status.Result == MusterBoxFfiResult.Ok;
        }

        /// <summary>
        /// Consume an FFI status: free any error message the FFI leaked, raise
        /// <see cref="OnError"/> on failure, and return the code/message pair.
        /// </summary>
        private SdkError ConsumeStatus(MusterBoxFfiStatus status)
        {
            SdkError error = new SdkError
            {
                Code = status.ErrorCode,
                Message = status.ErrorMessage != IntPtr.Zero
                    ? NativeString.FromUtf8CString(status.ErrorMessage)
                    : null,
            };
            if (status.ErrorMessage != IntPtr.Zero)
            {
                NativeBindings.musterbox_string_free(
                    new MusterBoxString { Data = status.ErrorMessage, Length = UIntPtr.Zero }
                );
            }
            if (status.Result != MusterBoxFfiResult.Ok)
            {
                OnError?.Invoke(error);
            }
            return error;
        }

        public void Initialize(string configJson)
        {
            if (_isInitialized)
            {
                Debug.LogWarning("[MusterBox] SDK already initialized");
                return;
            }

            uint abiVersion;
            try
            {
                abiVersion = NativeBindings.musterbox_abi_version();
            }
            catch (Exception ex)
            {
                Debug.LogError($"[MusterBox] Native plugin not available: {ex.Message}. " +
                    "Import the native library via MusterBox > Native Plugins.");
                return;
            }

            if (abiVersion != MusterBoxAbi.Version)
            {
                Debug.LogError($"[MusterBox] ABI version mismatch: native reports 0x{abiVersion:X8}, " +
                    $"this package requires 0x{MusterBoxAbi.Version:X8} (ABI {DecodeAbi(abiVersion)}). " +
                    "Update the MusterBox SDK package to match the native library.");
                return;
            }

            MusterBoxFfiStatus status = NativeBindings.musterbox_create(
                configJson,
                (UIntPtr)NativeString.Utf8ByteCount(configJson),
                out _handle
            );

            if (!IsOk(status))
            {
                ConsumeStatus(status);
                Debug.LogError($"[MusterBox] Failed to create SDK: error {status.ErrorCode}");
                _handle = IntPtr.Zero;
                return;
            }

            _isInitialized = true;
            Debug.Log("[MusterBox] SDK initialized");
        }

        private static string DecodeAbi(uint version)
        {
            return $"{version >> 16}.{(version >> 8) & 0xFF}.{version & 0xFF}";
        }

        public void Start()
        {
            if (!_isInitialized)
            {
                Debug.LogError("[MusterBox] SDK not initialized");
                return;
            }

            MusterBoxFfiStatus status = NativeBindings.musterbox_start(_handle);
            if (!IsOk(status))
            {
                SdkError error = ConsumeStatus(status);
                Debug.LogError($"[MusterBox] Failed to start SDK: {error.Code} {error.Message}");
                return;
            }

            Debug.Log("[MusterBox] SDK started");
        }

        public void Shutdown(MusterBoxShutdownMode mode = MusterBoxShutdownMode.Graceful)
        {
            if (!_isInitialized) return;

            MusterBoxFfiStatus status = NativeBindings.musterbox_shutdown(_handle, (uint)mode);
            if (!IsOk(status))
            {
                SdkError error = ConsumeStatus(status);
                Debug.LogError($"[MusterBox] Shutdown error: {error.Code} {error.Message}");
            }

            NativeBindings.musterbox_destroy(_handle);
            _handle = IntPtr.Zero;
            _isInitialized = false;
            Debug.Log("[MusterBox] SDK shutdown complete");
        }

        public void Authenticate(string identifier, string password)
        {
            if (!_isInitialized)
            {
                Debug.LogError("[MusterBox] SDK not initialized");
                return;
            }

            string json = JsonUtility.ToJson(
                new AuthPayload { identifier = identifier, password = password }
            );
            MusterBoxFfiStatus status = NativeBindings.musterbox_authenticate(
                _handle,
                json,
                (UIntPtr)NativeString.Utf8ByteCount(json),
                out MusterBoxString sessionId
            );

            if (!IsOk(status))
            {
                SdkError error = ConsumeStatus(status);
                Debug.LogError($"[MusterBox] Authentication failed: {error.Code} {error.Message}");
                return;
            }

            string sid = sessionId.Data != IntPtr.Zero
                ? NativeString.FromUtf8CString(sessionId.Data)
                : null;
            if (sessionId.Data != IntPtr.Zero)
            {
                NativeBindings.musterbox_string_free(sessionId);
            }
            Debug.Log($"[MusterBox] Authenticated, session: {sid}");
        }

        public void Logout()
        {
            if (!_isInitialized) return;
            MusterBoxFfiStatus status = NativeBindings.musterbox_logout(_handle);
            if (!IsOk(status))
            {
                ConsumeStatus(status);
            }
            Debug.Log("[MusterBox] Logged out");
        }

        /// <summary>
        /// Request a refresh of the SDK-owned session token. The response is
        /// <c>{"refreshed": bool}</c>; a missing session short-circuits to
        /// <c>refreshed:false</c> (never a fabricated success, never an error).
        /// </summary>
        public bool RefreshSession()
        {
            if (!_isInitialized)
            {
                Debug.LogError("[MusterBox] SDK not initialized");
                return false;
            }

            MusterBoxFfiStatus status = NativeBindings.musterbox_refresh_session(_handle, out MusterBoxBuffer buffer);
            if (!IsOk(status))
            {
                ConsumeStatus(status);
                return false;
            }

            string json = ReadBuffer(ref buffer);
            bool refreshed = false;
            try
            {
                RefreshedShape shape = JsonUtility.FromJson<RefreshedShape>(json);
                refreshed = shape != null && shape.refreshed;
            }
            catch (Exception) { /* malformed response is treated as not refreshed */ }
            Debug.Log($"[MusterBox] Session refresh: refreshed={refreshed}");
            return refreshed;
        }

        /// <summary>Non-token projection of the current session: authenticated,
        /// has_valid_token, game_id, session_id (JSON).</summary>
        public string GetSessionStatus()
        {
            if (!_isInitialized)
            {
                Debug.LogError("[MusterBox] SDK not initialized");
                return null;
            }

            MusterBoxFfiStatus status = NativeBindings.musterbox_get_session_status(_handle, out MusterBoxBuffer buffer);
            if (!IsOk(status))
            {
                ConsumeStatus(status);
                return null;
            }
            return ReadBuffer(ref buffer);
        }

        /// <summary>Secure-purchase preflight relay: sends a purchase request
        /// JSON ({item_id, amount}) and returns the SDK-owned outcome JSON.</summary>
        public string PurchaseRequest(string requestJson)
        {
            return PurchaseRelay("request", requestJson);
        }

        /// <summary>Secure-purchase PIN-verification relay: sends a verify JSON
        /// ({item_id, pin_session, pin}) and returns the SDK-owned outcome JSON.</summary>
        public string PurchaseVerify(string verifyJson)
        {
            return PurchaseRelay("verify", verifyJson);
        }

        /// <summary>Secure-purchase security-event relay: sends a report JSON
        /// ({item_id, event}) and returns the SDK-owned outcome JSON.</summary>
        public string PurchaseReport(string reportJson)
        {
            return PurchaseRelay("report", reportJson);
        }

        private string PurchaseRelay(string op, string json)
        {
            if (!_isInitialized)
            {
                Debug.LogError("[MusterBox] SDK not initialized");
                return null;
            }

            MusterBoxFfiStatus status;
            MusterBoxBuffer buffer;
            switch (op)
            {
                case "request":
                    status = NativeBindings.musterbox_purchase_request(_handle, json, (UIntPtr)NativeString.Utf8ByteCount(json), out buffer);
                    break;
                case "verify":
                    status = NativeBindings.musterbox_purchase_verify(_handle, json, (UIntPtr)NativeString.Utf8ByteCount(json), out buffer);
                    break;
                default:
                    status = NativeBindings.musterbox_purchase_report(_handle, json, (UIntPtr)NativeString.Utf8ByteCount(json), out buffer);
                    break;
            }

            if (!IsOk(status))
            {
                ConsumeStatus(status);
                return null;
            }
            return ReadBuffer(ref buffer);
        }

        private static string ReadBuffer(ref MusterBoxBuffer buffer)
        {
            if (buffer.Data == IntPtr.Zero) return null;
            string json = NativeString.FromUtf8(buffer.Data, (int)buffer.Length.ToUInt64());
            NativeBindings.musterbox_buffer_free(buffer);
            buffer = default;
            return json;
        }

        [Serializable]
        private sealed class RefreshedShape
        {
            public bool refreshed;
        }

        public void SubmitEvent(string eventType, byte[] payload)
        {
            if (!_isInitialized)
            {
                Debug.LogError("[MusterBox] SDK not initialized");
                return;
            }

            MusterBoxFfiStatus status = NativeBindings.musterbox_submit_event(
                _handle,
                eventType,
                (UIntPtr)NativeString.Utf8ByteCount(eventType),
                payload,
                (UIntPtr)(payload == null ? 0 : payload.Length),
                out MusterBoxString eventId
            );

            if (!IsOk(status))
            {
                SdkError error = ConsumeStatus(status);
                Debug.LogError($"[MusterBox] Submit event failed: {error.Code} {error.Message}");
                return;
            }

            if (eventId.Data != IntPtr.Zero)
            {
                NativeBindings.musterbox_string_free(eventId);
            }
            Debug.Log("[MusterBox] Event submitted");
        }

        private void Update()
        {
            if (!_isInitialized) return;

            while (true)
            {
                MusterBoxFfiStatus status = NativeBindings.musterbox_poll_event(_handle, out MusterBoxBuffer buffer);
                if (!IsOk(status))
                {
                    ConsumeStatus(status);
                    break;
                }
                if (buffer.Data == IntPtr.Zero) break;

                string json = NativeString.FromUtf8(buffer.Data, (int)buffer.Length.ToUInt64());
                NativeBindings.musterbox_buffer_free(buffer);

                SdkEvent evt = SdkEventParser.Parse(json);
                if (evt != null)
                {
                    OnEvent?.Invoke(evt);
                }
            }
        }

        private void OnApplicationPause(bool pauseStatus)
        {
            Debug.Log(pauseStatus
                ? "[MusterBox] Application paused"
                : "[MusterBox] Application resumed");
        }

        private void OnApplicationQuit()
        {
            Shutdown(MusterBoxShutdownMode.Graceful);
        }

        private void OnDestroy()
        {
            if (_isInitialized)
            {
                NativeBindings.musterbox_shutdown(_handle, 1);
                NativeBindings.musterbox_destroy(_handle);
                _handle = IntPtr.Zero;
                _isInitialized = false;
            }
        }
    }

    public enum MusterBoxShutdownMode
    {
        Graceful = 0,
        Forced = 1,
    }
}
