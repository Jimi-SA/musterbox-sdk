using System;
using System.Runtime.InteropServices;

namespace MusterBox.Native
{
    /// <summary>
    /// C ABI bindings for <c>libmusterbox_ffi</c>.
    ///
    /// Every function that reports an error returns a <see cref="MusterBoxFfiStatus"/>
    /// struct by value, matching the Rust <c>MusterBoxFfiStatus</c> layout. The
    /// adapter (not the FFI) is responsible for this type conversion: signatures
    /// here must always mirror <c>crates/musterbox-ffi/src/lib.rs</c>.
    /// </summary>
    internal static class NativeBindings
    {
        private const string DllName = "musterbox_ffi";

        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
        public static extern MusterBoxFfiStatus musterbox_check_environment_integrity(
            out MusterBoxBuffer outJson
        );

        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
        public static extern MusterBoxFfiStatus musterbox_create(
            [MarshalAs(UnmanagedType.LPUTF8Str)] string configJson,
            UIntPtr configLen,
            out IntPtr outHandle
        );

        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
        public static extern MusterBoxFfiStatus musterbox_start(IntPtr handle);

        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
        public static extern MusterBoxFfiStatus musterbox_shutdown(IntPtr handle, uint shutdownMode);

        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
        public static extern void musterbox_destroy(IntPtr handle);

        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
        public static extern MusterBoxFfiStatus musterbox_authenticate(
            IntPtr handle,
            [MarshalAs(UnmanagedType.LPUTF8Str)] string gameId,
            UIntPtr gameIdLen,
            [MarshalAs(UnmanagedType.LPUTF8Str)] string playerContextJson,
            UIntPtr playerContextLen,
            out MusterBoxString outSessionId
        );

        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
        public static extern MusterBoxFfiStatus musterbox_logout(IntPtr handle);

        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
        public static extern MusterBoxFfiStatus musterbox_submit_event(
            IntPtr handle,
            [MarshalAs(UnmanagedType.LPUTF8Str)] string eventType,
            UIntPtr eventTypeLen,
            byte[] payload,
            UIntPtr payloadLen,
            out MusterBoxString outEventId
        );

        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
        public static extern MusterBoxFfiStatus musterbox_poll_event(
            IntPtr handle,
            out MusterBoxBuffer outEventJson
        );

        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
        public static extern MusterBoxFfiStatus musterbox_poll_events(
            IntPtr handle,
            uint maxEvents,
            out MusterBoxBuffer outEventsJson
        );

        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
        public static extern MusterBoxFfiStatus musterbox_tick(
            IntPtr handle,
            uint maxCommands,
            uint maxTimers,
            uint maxElapsedMs,
            out MusterBoxBuffer outTickResultJson
        );

        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
        public static extern MusterBoxFfiStatus musterbox_get_status(
            IntPtr handle,
            out MusterBoxBuffer outStatusJson
        );

        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
        public static extern MusterBoxFfiStatus musterbox_get_diagnostics(
            IntPtr handle,
            out MusterBoxBuffer outDiagnosticsJson
        );

        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
        public static extern void musterbox_string_free(MusterBoxString str);

        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
        public static extern void musterbox_buffer_free(MusterBoxBuffer buffer);

        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint musterbox_abi_version();

        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr musterbox_sdk_version();

        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr musterbox_protocol_version();
    }
}
