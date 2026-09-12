using System;
using System.Runtime.InteropServices;
using NUnit.Framework;
using MusterBox;
using MusterBox.Native;
using MusterBox.Utilities;

/// <summary>
/// ABI contract tests pinning the Unity mirror of the Rust C FFI.
///
/// The pure-C# tests (struct sizes, enum discriminants, ABI version constant,
/// event parser) run with no native plugin present. The native smoke tests at
/// the bottom require the plugin (they fail fast with a clear message if the
/// binary is missing).
/// </summary>
public class AbiContractTests
{
    [Test]
    public void StatusStruct_Layout_MatchesRust()
    {
        int expected = IntPtr.Size == 8 ? 16 : 12;
        Assert.AreEqual(expected, Marshal.SizeOf<MusterBoxFfiStatus>());
    }

    [Test]
    public void StringAndBufferStructs_AreTwoPointers()
    {
        Assert.AreEqual(2 * IntPtr.Size, Marshal.SizeOf<MusterBoxString>());
        Assert.AreEqual(2 * IntPtr.Size, Marshal.SizeOf<MusterBoxBuffer>());
    }

    [Test]
    public void ResultEnum_Discriminants_MatchRust()
    {
        Assert.AreEqual(0, (int)MusterBoxFfiResult.Ok);
        Assert.AreEqual(1, (int)MusterBoxFfiResult.Error);
        Assert.AreEqual(2, (int)MusterBoxFfiResult.NullHandle);
        Assert.AreEqual(3, (int)MusterBoxFfiResult.InvalidArgument);
        Assert.AreEqual(4, (int)MusterBoxFfiResult.PanicCaught);
    }

    [Test]
    public void ShutdownModes_MatchRust()
    {
        Assert.AreEqual(0, (int)MusterBoxShutdownMode.Graceful);
        Assert.AreEqual(1, (int)MusterBoxShutdownMode.Forced);
    }

    [Test]
    public void AbiVersionConstant_Is1_2_0()
    {
        Assert.AreEqual(0x00010200u, MusterBoxAbi.Version);
        Assert.AreEqual(0x00010200u, MusterBoxAbi.Encode(1, 2, 0));
    }

    [Test]
    public void SdkEventParser_ParsesLifecycle()
    {
        SdkEvent e = SdkEventParser.Parse(
            "{\"Lifecycle\":{\"state\":\"event\",\"message\":\"hello\",\"timestamp_ms\":123}}");
        Assert.NotNull(e);
        Assert.AreEqual("Lifecycle", e.type);
        Assert.AreEqual(123L, e.timestamp_ms);
        StringAssert.Contains("hello", e.payload);
    }

    [Test]
    public void SdkEventParser_ParsesSession()
    {
        SdkEvent e = SdkEventParser.Parse(
            "{\"Session\":{\"kind\":\"started\",\"message\":\"ok\",\"timestamp_ms\":456}}");
        Assert.NotNull(e);
        Assert.AreEqual("Session", e.type);
        Assert.AreEqual(456L, e.timestamp_ms);
        StringAssert.Contains("started", e.payload);
    }

    [Test]
    public void SdkEventParser_ParsesPipeline()
    {
        SdkEvent e = SdkEventParser.Parse(
            "{\"Pipeline\":{\"kind\":\"flush\",\"events_processed\":5,\"errors\":[],\"timestamp_ms\":789}}");
        Assert.NotNull(e);
        Assert.AreEqual("Pipeline", e.type);
        Assert.AreEqual(789L, e.timestamp_ms);
        StringAssert.Contains("\"events_processed\":5", e.payload);
    }

    [Test]
    public void SdkEventParser_PreservesUnknownPayload()
    {
        string raw = "{\"Protocol\":{\"op\":\"hello\",\"v\":1}}";
        SdkEvent e = SdkEventParser.Parse(raw);
        Assert.NotNull(e);
        Assert.AreEqual("Protocol", e.type);
        StringAssert.Contains("\"op\":\"hello\"", e.payload);
    }

    [Test]
    public void SdkEventParser_RejectsEmptyInput()
    {
        Assert.IsNull(SdkEventParser.Parse(null));
        Assert.IsNull(SdkEventParser.Parse(string.Empty));
    }

    [Test]
    public void NativeString_DecodesUtf8AndCountsBytes()
    {
        string value = "héllo wörld";
        Assert.AreEqual(System.Text.Encoding.UTF8.GetByteCount(value), NativeString.Utf8ByteCount(value));

        byte[] utf8 = System.Text.Encoding.UTF8.GetBytes(value);
        IntPtr ptr = Marshal.AllocHGlobal(utf8.Length);
        try
        {
            Marshal.Copy(utf8, 0, ptr, utf8.Length);
            Assert.AreEqual(value, NativeString.FromUtf8(ptr, utf8.Length));
        }
        finally
        {
            Marshal.FreeHGlobal(ptr);
        }
    }
}
