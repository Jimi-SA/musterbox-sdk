using UnityEditor;
using UnityEngine;

namespace MusterBox.Editor
{
    public class DiagnosticsWindow : EditorWindow
    {
        private Vector2 _scrollPos;
        private string _diagnosticsJson = "{}";
        private bool _isRefreshing;

        [MenuItem("MusterBox/Diagnostics")]
        public static void ShowWindow()
        {
            DiagnosticsWindow window = GetWindow<DiagnosticsWindow>("MusterBox Diagnostics");
            window.minSize = new Vector2(400, 350);
        }

        private void OnGUI()
        {
            GUILayout.Label("Runtime Diagnostics", EditorStyles.boldLabel);
            GUILayout.Space(10);

            EditorGUI.BeginDisabledGroup(_isRefreshing);
            if (GUILayout.Button("Refresh", GUILayout.Height(30)))
            {
                RefreshDiagnostics();
            }
            EditorGUI.EndDisabledGroup();

            GUILayout.Space(10);

            _scrollPos = EditorGUILayout.BeginScrollView(_scrollPos);
            GUILayout.Label("Diagnostics JSON:", EditorStyles.label);
            GUILayout.TextArea(_diagnosticsJson, GUILayout.ExpandHeight(true));
            EditorGUILayout.EndScrollView();

            GUILayout.Space(10);

            EditorGUILayout.BeginHorizontal();
            if (GUILayout.Button("Copy to Clipboard"))
            {
                EditorGUIUtility.systemCopyBuffer = _diagnosticsJson;
                Debug.Log("[MusterBox] Diagnostics copied to clipboard");
            }
            if (GUILayout.Button("Export to File"))
            {
                string path = EditorUtility.SaveFilePanel("Export Diagnostics", "", "musterbox-diagnostics.json", "json");
                if (!string.IsNullOrEmpty(path))
                {
                    System.IO.File.WriteAllText(path, _diagnosticsJson);
                    Debug.Log($"[MusterBox] Diagnostics exported to {path}");
                }
            }
            EditorGUILayout.EndHorizontal();
        }

        private void RefreshDiagnostics()
        {
            _isRefreshing = true;
            _diagnosticsJson = "{\n" +
                "  \"sdk_version\": \"1.0.0\",\n" +
                "  \"abi_version\": \"1.0.0\",\n" +
                "  \"protocol_version\": \"1.0\",\n" +
                "  \"platform\": \"" + Application.platform + "\",\n" +
                "  \"unity_version\": \"" + Application.unityVersion + "\",\n" +
                "  \"status\": \"running\",\n" +
                "  \"timestamp\": \"" + System.DateTime.UtcNow.ToString("o") + "\"\n" +
                "}";
            _isRefreshing = false;
            Debug.Log("[MusterBox] Diagnostics refreshed");
        }
    }
}
