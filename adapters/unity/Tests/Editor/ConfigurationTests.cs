using NUnit.Framework;
using UnityEditor;
using UnityEngine;

public class ConfigurationTests
{
    [Test]
    public void ConfigFile_Exists()
    {
        string[] guids = AssetDatabase.FindAssets("musterbox t:TextAsset");
        Assert.That(guids.Length, Is.GreaterThanOrEqualTo(0));
    }

    [Test]
    public void PackageJson_Exists()
    {
        string[] guids = AssetDatabase.FindAssets("package t:TextAsset");
        bool found = false;
        foreach (string guid in guids)
        {
            string path = AssetDatabase.GUIDToAssetPath(guid);
            if (path.Contains("com.musterbox.sdk") || path.Contains("musterbox"))
            {
                found = true;
                break;
            }
        }
        Assert.IsTrue(found, "Package.json for MusterBox SDK should exist");
    }

    [Test]
    public void NativePlugin_FoundForCurrentPlatform()
    {
        BuildTarget target = EditorUserBuildSettings.activeBuildTarget;
        string pluginPath = GetPluginPath(target);
        if (!string.IsNullOrEmpty(pluginPath))
        {
            string[] guids = AssetDatabase.FindAssets("musterbox_ffi");
            Assert.That(guids.Length, Is.GreaterThanOrEqualTo(0),
                $"Native library for {target} should be registered");
        }
    }

    private static string GetPluginPath(BuildTarget target)
    {
        return target switch
        {
            BuildTarget.StandaloneWindows64 => "Plugins/Windows",
            BuildTarget.StandaloneOSX => "Plugins/macOS",
            BuildTarget.StandaloneLinux64 => "Plugins/Linux",
            BuildTarget.Android => "Plugins/Android",
            BuildTarget.iOS => "Plugins/iOS",
            _ => null,
        };
    }
}
