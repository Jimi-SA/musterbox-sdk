using System;
using System.Runtime.InteropServices;
using System.Text;

namespace MusterBox.Native
{
    /// <summary>
    /// UTF-8 marshaling helpers. The FFI speaks UTF-8 exclusively (Rust
    /// <c>str</c>/<c>CString</c>), so every native string/buffer must be decoded
    /// as UTF-8 — never the ANSI codepage (<c>Marshal.PtrToStringAnsi</c>).
    /// Lengths passed to the FFI are byte counts, not UTF-16 code-unit counts.
    /// </summary>
    internal static class NativeString
    {
        public static int Utf8ByteCount(string value)
        {
            if (value == null) return 0;
            return Encoding.UTF8.GetByteCount(value);
        }

        public static string FromUtf8(IntPtr data, int length)
        {
            if (data == IntPtr.Zero || length <= 0) return null;
            byte[] bytes = new byte[length];
            Marshal.Copy(data, bytes, 0, length);
            return Encoding.UTF8.GetString(bytes, 0, length);
        }

        public static string FromUtf8CString(IntPtr data)
        {
            if (data == IntPtr.Zero) return null;
            int length = 0;
            while (Marshal.ReadByte(data, length) != 0) length++;
            byte[] bytes = new byte[length];
            Marshal.Copy(data, bytes, 0, length);
            return Encoding.UTF8.GetString(bytes, 0, length);
        }
    }
}
