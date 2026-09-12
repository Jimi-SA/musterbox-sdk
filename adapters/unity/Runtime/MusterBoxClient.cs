using System;
using UnityEngine;
using MusterBox.Native;

namespace MusterBox
{
    /// <summary>
    /// Wire payload for the SDK `authenticate` call. Field names must match the
    /// backend LoginDto (`identifier`, `password`).
    /// </summary>
    [Serializable]
    public class AuthPayload
    {
        public string identifier;
        public string password;
    }

    /// <summary>
    /// High-level client API over the MusterBox C ABI. All strings crossing the
    /// boundary are UTF-8: lengths are byte counts and decoded text uses UTF-8.
    /// </summary>
    public class MusterBoxClient
    {
        private readonly IntPtr _handle;

        internal MusterBoxClient(IntPtr handle)
        {
            _handle = handle;
        }

        /// <summary>Unwrap the FFI result and release any leaked error message.</summary>
        private static MusterBoxFfiResult ToResult(MusterBoxFfiStatus status)
        {
            if (status.ErrorMessage != IntPtr.Zero)
            {
                NativeBindings.musterbox_string_free(
                    new MusterBoxString { Data = status.ErrorMessage, Length = UIntPtr.Zero }
                );
            }
            return status.Result;
        }

        public MusterBoxFfiResult Authenticate(string identifier, string password)
        {
            string json = JsonUtility.ToJson(
                new AuthPayload { identifier = identifier, password = password }
            );
            MusterBoxFfiStatus status = NativeBindings.musterbox_authenticate(
                _handle,
                json,
                (UIntPtr)NativeString.Utf8ByteCount(json),
                out MusterBoxString sessionId
            );
            MusterBoxFfiResult result = ToResult(status);
            if (result == MusterBoxFfiResult.Ok && sessionId.Data != IntPtr.Zero)
            {
                string sid = NativeString.FromUtf8CString(sessionId.Data);
                NativeBindings.musterbox_string_free(sessionId);
                Debug.Log($"[MusterBox] Authenticated: {sid}");
            }
            return result;
        }

        public MusterBoxFfiResult Logout()
        {
            return ToResult(NativeBindings.musterbox_logout(_handle));
        }

        public MusterBoxFfiResult SubmitEvent(string eventType, byte[] payload)
        {
            MusterBoxFfiStatus status = NativeBindings.musterbox_submit_event(
                _handle,
                eventType,
                (UIntPtr)NativeString.Utf8ByteCount(eventType),
                payload,
                (UIntPtr)(payload == null ? 0 : payload.Length),
                out MusterBoxString eventId
            );
            MusterBoxFfiResult result = ToResult(status);
            if (result == MusterBoxFfiResult.Ok && eventId.Data != IntPtr.Zero)
            {
                NativeBindings.musterbox_string_free(eventId);
            }
            return result;
        }

        public MusterBoxFfiResult PollEvent(out string eventJson)
        {
            MusterBoxFfiStatus status = NativeBindings.musterbox_poll_event(_handle, out MusterBoxBuffer buffer);
            MusterBoxFfiResult result = ToResult(status);
            eventJson = ReadBufferJson(result, buffer);
            return result;
        }

        public MusterBoxFfiResult PollEvents(uint maxEvents, out string eventsJson)
        {
            MusterBoxFfiStatus status = NativeBindings.musterbox_poll_events(_handle, maxEvents, out MusterBoxBuffer buffer);
            MusterBoxFfiResult result = ToResult(status);
            eventsJson = ReadBufferJson(result, buffer);
            return result;
        }

        public MusterBoxFfiResult GetStatus(out string statusJson)
        {
            MusterBoxFfiStatus status = NativeBindings.musterbox_get_status(_handle, out MusterBoxBuffer buffer);
            MusterBoxFfiResult result = ToResult(status);
            statusJson = ReadBufferJson(result, buffer);
            return result;
        }

        public MusterBoxFfiResult GetDiagnostics(out string diagnosticsJson)
        {
            MusterBoxFfiStatus status = NativeBindings.musterbox_get_diagnostics(_handle, out MusterBoxBuffer buffer);
            MusterBoxFfiResult result = ToResult(status);
            diagnosticsJson = ReadBufferJson(result, buffer);
            return result;
        }

        public MusterBoxFfiResult CheckEnvironmentIntegrity(out string json)
        {
            MusterBoxFfiStatus status = NativeBindings.musterbox_check_environment_integrity(out MusterBoxBuffer buffer);
            MusterBoxFfiResult result = ToResult(status);
            json = ReadBufferJson(result, buffer);
            return result;
        }

        private static string ReadBufferJson(MusterBoxFfiResult result, MusterBoxBuffer buffer)
        {
            if (result == MusterBoxFfiResult.Ok && buffer.Data != IntPtr.Zero)
            {
                string json = NativeString.FromUtf8(buffer.Data, (int)buffer.Length.ToUInt64());
                NativeBindings.musterbox_buffer_free(buffer);
                return json;
            }
            if (buffer.Data != IntPtr.Zero)
            {
                NativeBindings.musterbox_buffer_free(buffer);
            }
            return null;
        }
    }
}
