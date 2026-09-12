using System;
using System.Runtime.InteropServices;
using System.Text;
using UnityEngine;

namespace MusterBox.WebGL
{
    /// <summary>
    /// P/Invoke declarations for the <c>musterbox_webgl.jslib</c> bridge.
    ///
    /// There is no native C ABI on the web: the jslib relays every call to the
    /// certified JS SDK facade (<c>window.MusterBoxWeb</c>) installed by the
    /// MusterBox WebGL index template. String arguments travel as UTF-8 byte
    /// arrays plus explicit byte lengths; returned pointers are NUL-terminated
    /// UTF-8 C strings that must be released with <see cref="MusterBoxWeb_Free"/>.
    ///
    /// The <c>__Internal</c> calls are only valid from a WebGL player build;
    /// call sites must gate on <see cref="IsWeb"/> first.
    /// </summary>
    internal static class MusterBoxWebGlInterop
    {
        private const string Library = "__Internal";

        public static bool IsWeb => Application.platform == RuntimePlatform.WebGLPlayer;

        [DllImport(Library)]
        public static extern int MusterBoxWeb_Available();

        [DllImport(Library)]
        public static extern void MusterBoxWeb_Create(byte[] config, int configLen);

        [DllImport(Library)]
        public static extern void MusterBoxWeb_Authenticate(
            byte[] identifier, int identifierLen,
            byte[] password, int passwordLen);

        [DllImport(Library)]
        public static extern void MusterBoxWeb_Refresh();

        [DllImport(Library)]
        public static extern void MusterBoxWeb_Logout();

        [DllImport(Library)]
        public static extern void MusterBoxWeb_Flush();

        [DllImport(Library)]
        public static extern IntPtr MusterBoxWeb_PollResult();

        [DllImport(Library)]
        public static extern IntPtr MusterBoxWeb_Start();

        [DllImport(Library)]
        public static extern IntPtr MusterBoxWeb_SubmitEvent(
            byte[] kind, int kindLen,
            byte[] payload, int payloadLen);

        [DllImport(Library)]
        public static extern IntPtr MusterBoxWeb_Tick();

        [DllImport(Library)]
        public static extern IntPtr MusterBoxWeb_PollEvents(int maxEvents);

        [DllImport(Library)]
        public static extern IntPtr MusterBoxWeb_GetStatus();

        [DllImport(Library)]
        public static extern IntPtr MusterBoxWeb_GetDiagnostics();

        [DllImport(Library)]
        public static extern void MusterBoxWeb_SetTitle(byte[] title, int titleLen);

        [DllImport(Library)]
        public static extern void MusterBoxWeb_Shutdown();

        [DllImport(Library)]
        public static extern void MusterBoxWeb_Free(IntPtr ptr);

        public static byte[] ToUtf8(string value)
        {
            return value == null ? new byte[0] : Encoding.UTF8.GetBytes(value);
        }
    }
}
