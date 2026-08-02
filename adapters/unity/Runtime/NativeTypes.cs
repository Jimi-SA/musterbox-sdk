using System;
using System.Runtime.InteropServices;

namespace MusterBox.Native
{
    internal enum MusterBoxFfiResult
    {
        Ok = 0,
        Error = 1,
        NullHandle = 2,
        InvalidArgument = 3,
        PanicCaught = 4,
    }

    [StructLayout(LayoutKind.Sequential)]
    internal struct MusterBoxString
    {
        public IntPtr Data;
        public UIntPtr Length;
    }

    [StructLayout(LayoutKind.Sequential)]
    internal struct MusterBoxBuffer
    {
        public IntPtr Data;
        public UIntPtr Length;
    }

    /// <summary>
    /// ABI-compatible return value for every C FFI function in
    /// <c>musterbox_ffi</c>. Must mirror the Rust
    /// <c>MusterBoxFfiStatus { result, error_code, error_message }</c> layout:
    /// a 16-byte struct returned by value on 64-bit targets.
    /// </summary>
    [StructLayout(LayoutKind.Sequential)]
    internal struct MusterBoxFfiStatus
    {
        public MusterBoxFfiResult Result;
        public uint ErrorCode;
        public IntPtr ErrorMessage;
    }

    /// <summary>
    /// Frozen ABI version, encoded as (major &lt;&lt; 16) | (minor &lt;&lt; 8) | patch,
    /// matching <c>crates/musterbox-ffi/src/lib.rs</c> (ABI_VERSION_MAJOR/MINOR/PATCH)
    /// and <c>musterbox_abi_version()</c>. ABI 1.0.0 == 0x00010000.
    /// </summary>
    internal static class MusterBoxAbi
    {
        public const uint Version = 0x00010000;

        public static uint Encode(uint major, uint minor, uint patch)
        {
            return (major << 16) | (minor << 8) | patch;
        }
    }
}
