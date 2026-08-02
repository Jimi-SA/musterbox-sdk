using System.Collections;
using NUnit.Framework;
using UnityEngine;
using UnityEngine.TestTools;
using MusterBox;
using MusterBox.Native;

public class MusterBoxSdkTests
{
    private const string ValidConfig = @"{
    ""schema_version"": 1,
    ""game"": {
        ""game_id"": ""test-game"",
        ""display_name"": ""Test"",
        ""environment"": ""sandbox""
    },
    ""sdk"": {
        ""log_level"": ""info"",
        ""offline_buffering"": true,
        ""event_queue_capacity"": 256,
        ""shutdown_timeout_ms"": 1000
    },
    ""events"": {
        ""batch_size"": 10,
        ""flush_interval_ms"": 500,
        ""max_event_size_bytes"": 65536
    },
    ""session"": {
        ""token_refresh_threshold_percent"": 80,
        ""credential_store_type"": ""in_memory""
    },
    ""websocket"": {
        ""connect_timeout_ms"": 5000,
        ""heartbeat_interval_ms"": 30000,
        ""heartbeat_timeout_ms"": 10000,
        ""max_missed_heartbeats"": 3,
        ""reconnect_delay_ms"": 1000,
        ""max_reconnect_attempts"": 3,
        ""resume_lifetime_secs"": 300
    }
}";

    [UnityTest]
    public IEnumerator Initialize_WithValidConfig_Succeeds()
    {
        MusterBoxSdk.Instance.Initialize(ValidConfig);
        Assert.IsTrue(MusterBoxSdk.Instance.IsInitialized);
        MusterBoxSdk.Instance.Shutdown();
        yield return null;
    }

    [UnityTest]
    public IEnumerator Initialize_WithInvalidConfig_FailsGracefully()
    {
        LogAssert.ignoreFailingMessages = true;
        MusterBoxSdk.Instance.Initialize("");
        Assert.IsFalse(MusterBoxSdk.Instance.IsInitialized);
        yield return null;
    }

    [UnityTest]
    public IEnumerator Start_BeforeInitialize_FailsGracefully()
    {
        LogAssert.ignoreFailingMessages = true;
        MusterBoxSdk.Instance.Start();
        Assert.IsFalse(MusterBoxSdk.Instance.IsInitialized);
        yield return null;
    }

    [UnityTest]
    public IEnumerator Shutdown_BeforeInitialize_DoesNotThrow()
    {
        MusterBoxSdk.Instance.Shutdown();
        Assert.IsFalse(MusterBoxSdk.Instance.IsInitialized);
        yield return null;
    }

    [UnityTest]
    public IEnumerator Initialize_ThenStart_Succeeds()
    {
        MusterBoxSdk.Instance.Initialize(ValidConfig);
        Assert.IsTrue(MusterBoxSdk.Instance.IsInitialized);
        MusterBoxSdk.Instance.Start();
        MusterBoxSdk.Instance.Shutdown();
        yield return null;
    }

    [UnityTest]
    public IEnumerator Singleton_Instance_IsSame()
    {
        MusterBoxSdk first = MusterBoxSdk.Instance;
        MusterBoxSdk second = MusterBoxSdk.Instance;
        Assert.AreEqual(first, second);
        yield return null;
    }

    [Test]
    public void AbiVersion_MatchesPackageContract()
    {
        uint version = NativeBindings.musterbox_abi_version();
        Assert.AreEqual(MusterBoxAbi.Version, version);
    }

    [Test]
    public void CheckEnvironmentIntegrity_ReturnsJson()
    {
        string json;
        bool ok = MusterBoxSdk.CheckEnvironmentIntegrity(out json);
        Assert.IsTrue(ok);
        Assert.IsNotNull(json);
        Assert.IsNotEmpty(json);
    }
}
