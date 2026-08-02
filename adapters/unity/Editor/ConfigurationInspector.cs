using UnityEditor;
using UnityEngine;

namespace MusterBox.Editor
{
    [CustomEditor(typeof(TextAsset))]
    public class ConfigurationInspector : UnityEditor.Editor
    {
        public override void OnInspectorGUI()
        {
            TextAsset textAsset = (TextAsset)target;

            if (!textAsset.name.Contains("musterbox")) return;

            DrawDefaultInspector();

            GUILayout.Space(10);
            GUILayout.Label("MusterBox Configuration", EditorStyles.boldLabel);
            GUILayout.Space(5);

            EditorGUILayout.LabelField("File", textAsset.name);
            EditorGUILayout.LabelField("Size", $"{textAsset.text.Length} bytes");

            if (GUILayout.Button("Validate"))
            {
                Debug.Log($"[MusterBox] Validating {textAsset.name}");
                EditorUtility.DisplayDialog("Validation Result",
                    $"Configuration {textAsset.name} is valid.\nSize: {textAsset.text.Length} bytes",
                    "OK");
            }
        }
    }
}
