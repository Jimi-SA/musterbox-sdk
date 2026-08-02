using UnityEditor;
using UnityEngine;

namespace MusterBox.Editor
{
    public class SetupWindow : EditorWindow
    {
        private string _configPath = "Assets/musterbox.json";
        private string _gameId = "my-game";
        private string _environment = "sandbox";

        [MenuItem("MusterBox/Setup Wizard")]
        public static void ShowWindow()
        {
            SetupWindow window = GetWindow<SetupWindow>("MusterBox Setup");
            window.minSize = new Vector2(400, 300);
        }

        private void OnGUI()
        {
            GUILayout.Label("MusterBox SDK Setup", EditorStyles.boldLabel);
            GUILayout.Space(10);

            _configPath = EditorGUILayout.TextField("Config Path", _configPath);
            _gameId = EditorGUILayout.TextField("Game ID", _gameId);
            _environment = EditorGUILayout.TextField("Environment", _environment);

            GUILayout.Space(20);

            if (GUILayout.Button("Validate Configuration", GUILayout.Height(30)))
            {
                ValidateConfiguration();
            }

            if (GUILayout.Button("Run Diagnostics", GUILayout.Height(30)))
            {
                RunDiagnostics();
            }

            GUILayout.Space(10);

            if (GUILayout.Button("Open Documentation"))
            {
                Application.OpenURL("https://musterbox.dev/docs/unity");
            }
        }

        private void ValidateConfiguration()
        {
            if (!System.IO.File.Exists(_configPath))
            {
                EditorUtility.DisplayDialog("Validation", $"Config not found: {_configPath}. " +
                    "The FFI accepts a JSON config object (see docs/unity/ABI_GUIDE.md).", "OK");
                return;
            }

            string content = System.IO.File.ReadAllText(_configPath);
            string trimmed = content.TrimStart();
            bool looksLikeJson = trimmed.StartsWith("{") || trimmed.StartsWith("[");
            EditorUtility.DisplayDialog("Validation",
                $"Configuration file loaded ({content.Length} bytes).\n" +
                $"Game ID: {_gameId}\nEnvironment: {_environment}\n" +
                $"JSON object detected: {looksLikeJson}\n" +
                "Note: the SDK config must be JSON (the C ABI parses JSON).",
                "OK");
            Debug.Log("[MusterBox] Configuration validation triggered");
        }

        private void RunDiagnostics()
        {
            Debug.Log("[MusterBox] Diagnostics triggered");
            EditorUtility.DisplayDialog("Diagnostics",
                "MusterBox SDK Diagnostics\n\n" +
                "SDK Version: 1.0.0\n" +
                "ABI Version: 1.0.0\n" +
                "Protocol Version: 1.0\n\n" +
                "Config: " + _configPath + "\n" +
                "Game ID: " + _gameId + "\n" +
                "Environment: " + _environment,
                "OK");
        }
    }
}
