using UnityEditor;
using UnityEditor.Build;
using UnityEditor.Build.Reporting;
using UnityEngine;

namespace MusterBox.Editor
{
    /// <summary>
    /// Validates that the native plugin for the target platform is present under
    /// Assets/Plugins before the build. The UPM archive ships no binaries; run
    /// <c>MusterBox > Native Plugins > Import</c> to provision them from the SDK
    /// repo's dist/native/ tree, or drop them in manually per docs/unity/ABI_GUIDE.md.
    /// </summary>
    public class BuildProcessor : IPreprocessBuildWithReport, IPostprocessBuildWithReport
    {
        public int callbackOrder => 0;

        public void OnPreprocessBuild(BuildReport report)
        {
            Debug.Log("[MusterBox] Preprocessing build for " + report.summary.platform);
            if (report.summary.platform == BuildTarget.WebGL)
            {
                // WebGL has no native ABI: the package ships a jslib plugin
                // (Runtime/Plugins/WebGL/musterbox_webgl.jslib) that relays to
                // the certified JS SDK. The game project must select the
                // "MusterBox" WebGL template so window.MusterBoxWeb exists.
                Debug.Log("[MusterBox] WebGL: using jslib bridge + MusterBox WebGL template " +
                    "(Player Settings > WebGL > WebGL Template)");
                return;
            }
            ValidateNativeLibraries(report.summary.platform);
        }

        public void OnPostprocessBuild(BuildReport report)
        {
            Debug.Log("[MusterBox] Postprocessing build complete");
        }

        private static void ValidateNativeLibraries(BuildTarget target)
        {
            string[] expected = ExpectedPluginFiles(target);
            if (expected == null)
            {
                Debug.LogWarning($"[MusterBox] No native library mapping for platform: {target}");
                return;
            }

            foreach (string file in expected)
            {
                if (System.IO.File.Exists(file))
                {
                    Debug.Log($"[MusterBox] Native library found: {file}");
                }
                else
                {
                    Debug.LogWarning($"[MusterBox] Native library not found: {file}. " +
                        "Run `MusterBox > Native Plugins > Import (Current Platform)` " +
                        "after building the native libraries (CI build matrix).");
                }
            }
        }

        private static string[] ExpectedPluginFiles(BuildTarget target)
        {
            switch (target)
            {
                case BuildTarget.StandaloneWindows64:
                    return new[] { "Assets/Plugins/Windows/musterbox_ffi.dll" };
                case BuildTarget.StandaloneOSX:
                    return new[]
                    {
                        "Assets/Plugins/macOS/x86_64/libmusterbox_ffi.dylib",
                        "Assets/Plugins/macOS/arm64/libmusterbox_ffi.dylib",
                    };
                case BuildTarget.StandaloneLinux64:
                    return new[] { "Assets/Plugins/Linux/libmusterbox_ffi.so" };
                case BuildTarget.Android:
                    return new[] { "Assets/Plugins/Android/arm64-v8a/libmusterbox_ffi.so" };
                case BuildTarget.iOS:
                    return new[] { "Assets/Plugins/iOS/libmusterbox_ffi.a" };
                default:
                    return null;
            }
        }
    }
}
