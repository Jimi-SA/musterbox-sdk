using System.Collections.Generic;
using System.IO;
using UnityEditor;
using UnityEngine;

namespace MusterBox.Editor
{
    /// <summary>
    /// Provisions the native libmusterbox_ffi binaries that the UPM archive
    /// deliberately does not ship. Copies artifacts from the SDK repo's
    /// dist/native/ tree into Assets/Plugins/ and applies the correct
    /// PluginImporter settings (platform enablement, CPU, Android ABI).
    ///
    /// Layout produced (mirrors scripts/package-unity.sh platform mapping):
    ///   Windows/  musterbox_ffi.dll                     (x86_64)
    ///   macOS/    x86_64/libmusterbox_ffi.dylib         (x86_64-apple-darwin)
    ///   macOS/    arm64/libmusterbox_ffi.dylib          (aarch64-apple-darwin)
    ///   Linux/    libmusterbox_ffi.so                   (x86_64)
    ///   Android/  arm64-v8a/libmusterbox_ffi.so         (aarch64-linux-android)
    ///   iOS/      libmusterbox_ffi.a                    (aarch64-apple-ios, device)
    /// </summary>
    public static class NativePluginImporter
    {
        private const string SourcePrefKey = "MusterBox.NativePluginSource";
        private const string DestRoot = "Assets/Plugins";

        private static readonly Dictionary<string, string[]> TripleToRel =
            new Dictionary<string, string[]>
            {
                ["x86_64-pc-windows-msvc"] = new[] { "Windows", "musterbox_ffi.dll" },
                ["x86_64-apple-darwin"] = new[] { "macOS/x86_64", "libmusterbox_ffi.dylib" },
                ["aarch64-apple-darwin"] = new[] { "macOS/arm64", "libmusterbox_ffi.dylib" },
                ["x86_64-unknown-linux-gnu"] = new[] { "Linux", "libmusterbox_ffi.so" },
                ["aarch64-linux-android"] = new[] { "Android/arm64-v8a", "libmusterbox_ffi.so" },
                ["aarch64-apple-ios"] = new[] { "iOS", "libmusterbox_ffi.a" },
            };

        [MenuItem("MusterBox/Native Plugins/Import (Current Platform)")]
        public static void ImportCurrentPlatform()
        {
            string source = ResolveSource();
            if (source == null) return;

            BuildTarget target = EditorUserBuildSettings.activeBuildTarget;
            string[] triples = TriplesForTarget(target);
            if (triples == null)
            {
                Debug.LogWarning($"[MusterBox] No native mapping for platform: {target}");
                return;
            }

            int copied = 0;
            foreach (string triple in triples)
            {
                if (!TripleToRel.TryGetValue(triple, out string[] mapping)) continue;
                if (!TryFindArtifact(source, mapping, out string artifact))
                {
                    Debug.LogWarning($"[MusterBox] Skipping {triple}: artifact not found in {source}");
                    continue;
                }
                CopyAndConfigure(artifact, mapping[0], mapping[1], TargetForTriple(triple));
                copied++;
            }
            AssetDatabase.Refresh();
            if (copied == 0)
            {
                Debug.LogError($"[MusterBox] No native artifacts imported for {target}. " +
                    "Run the CI build matrix (or `cargo build`) first.");
            }
            else
            {
                Debug.Log($"[MusterBox] Imported {copied} native plugin(s) for {target}");
            }
        }

        [MenuItem("MusterBox/Native Plugins/Import (All Platforms)")]
        public static void ImportAllPlatforms()
        {
            string source = ResolveSource();
            if (source == null) return;

            int copied = 0;
            foreach (KeyValuePair<string, string[]> entry in TripleToRel)
            {
                if (!TryFindArtifact(source, entry.Value, out string artifact))
                {
                    Debug.LogWarning($"[MusterBox] Skipping {entry.Key}: artifact not found");
                    continue;
                }
                BuildTarget target = TargetForTriple(entry.Key);
                CopyAndConfigure(artifact, entry.Value[0], entry.Value[1], target);
                copied++;
            }
            AssetDatabase.Refresh();
            Debug.Log($"[MusterBox] Imported {copied} native plugin(s)");
        }

        [MenuItem("MusterBox/Native Plugins/Validate Imported")]
        public static void ValidateImported()
        {
            int present = 0;
            int missing = 0;
            foreach (KeyValuePair<string, string[]> entry in TripleToRel)
            {
                string path = Path.Combine(DestRoot, Path.Combine(entry.Value[0], entry.Value[1]));
                if (File.Exists(path))
                {
                    present++;
                }
                else
                {
                    missing++;
                    Debug.LogWarning($"[MusterBox] Missing plugin: {path}");
                }
            }
            Debug.Log($"[MusterBox] Plugins present: {present}, missing: {missing}");
        }

        private static string ResolveSource()
        {
            string saved = EditorPrefs.GetString(SourcePrefKey, string.Empty);
            if (Directory.Exists(Path.Combine(saved, "native"))) return saved;

            string candidate = WalkUpForDist(Application.dataPath);
            if (candidate != null) return candidate;

            string chosen = EditorUtility.OpenFolderPanel(
                "Select the musterbox-sdk repo root", "", "musterbox-sdk");
            if (string.IsNullOrEmpty(chosen)) return null;
            EditorPrefs.SetString(SourcePrefKey, chosen);
            return chosen;
        }

        private static string WalkUpForDist(string start)
        {
            string dir = new DirectoryInfo(start).Parent?.FullName;
            while (dir != null)
            {
                if (Directory.Exists(Path.Combine(dir, "dist", "native")))
                {
                    return Path.Combine(dir, "dist");
                }
                dir = new DirectoryInfo(dir).Parent?.FullName;
            }
            return null;
        }

        private static bool TryFindArtifact(string source, string[] mapping, out string artifact)
        {
            artifact = null;
            foreach (string triple in TripleToRel.Keys)
            {
                if (TripleToRel[triple][0] == mapping[0] && TripleToRel[triple][1] == mapping[1])
                {
                    string candidate = Path.Combine(source, "native", triple, mapping[1]);
                    if (File.Exists(candidate))
                    {
                        artifact = candidate;
                        return true;
                    }
                }
            }
            return false;
        }

        private static void CopyAndConfigure(string artifact, string platformDir, string fileName, BuildTarget target)
        {
            string destDir = Path.Combine(DestRoot, platformDir);
            Directory.CreateDirectory(destDir);
            string dest = Path.Combine(destDir, fileName);
            File.Copy(artifact, dest, true);
            AssetDatabase.ImportAsset(dest);

            PluginImporter importer = AssetImporter.GetAtPath(dest) as PluginImporter;
            if (importer == null)
            {
                Debug.LogWarning($"[MusterBox] No PluginImporter for {dest}");
                return;
            }

            importer.SetCompatibleWithEditor(false);
            importer.SetCompatibleWithAnyPlatform(false);
            importer.SetCompatibleWithPlatform(target, true);

            if (target == BuildTarget.Android)
            {
                importer.SetPlatformData(BuildTarget.Android, "CPU", "ARM64");
            }
            else if (target == BuildTarget.StandaloneOSX)
            {
                importer.SetPlatformData(
                    BuildTarget.StandaloneOSX,
                    "CPU",
                    platformDir.Contains("arm64") ? "arm64" : "x86_64");
            }
            else if (target == BuildTarget.StandaloneWindows64)
            {
                importer.SetPlatformData(BuildTarget.StandaloneWindows64, "CPU", "x86_64");
            }
            else if (target == BuildTarget.StandaloneLinux64)
            {
                importer.SetPlatformData(BuildTarget.StandaloneLinux64, "CPU", "x86_64");
            }

            importer.SaveAndReimport();
            Debug.Log($"[MusterBox] Imported {fileName} -> {destDir} ({target})");
        }

        private static string[] TriplesForTarget(BuildTarget target)
        {
            switch (target)
            {
                case BuildTarget.StandaloneWindows64: return new[] { "x86_64-pc-windows-msvc" };
                case BuildTarget.StandaloneOSX: return new[] { "x86_64-apple-darwin", "aarch64-apple-darwin" };
                case BuildTarget.StandaloneLinux64: return new[] { "x86_64-unknown-linux-gnu" };
                case BuildTarget.Android: return new[] { "aarch64-linux-android" };
                case BuildTarget.iOS: return new[] { "aarch64-apple-ios" };
                default: return null;
            }
        }

        private static BuildTarget TargetForTriple(string triple)
        {
            switch (triple)
            {
                case "x86_64-pc-windows-msvc": return BuildTarget.StandaloneWindows64;
                case "x86_64-apple-darwin":
                case "aarch64-apple-darwin": return BuildTarget.StandaloneOSX;
                case "x86_64-unknown-linux-gnu": return BuildTarget.StandaloneLinux64;
                case "aarch64-linux-android": return BuildTarget.Android;
                case "aarch64-apple-ios": return BuildTarget.iOS;
                default: return BuildTarget.NoTarget;
            }
        }
    }
}
