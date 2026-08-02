using UnityEngine;

namespace MusterBox.Utilities
{
    public static class JsonHelper
    {
        public static string Serialize<T>(T obj)
        {
            return JsonUtility.ToJson(obj);
        }

        public static T Deserialize<T>(string json)
        {
            return JsonUtility.FromJson<T>(json);
        }

        public static T[] ArrayFromJson<T>(string json)
        {
            string wrapped = "{\"items\":" + json + "}";
            Wrapper<T> wrapper = JsonUtility.FromJson<Wrapper<T>>(wrapped);
            return wrapper.items;
        }

        [System.Serializable]
        private class Wrapper<T>
        {
            public T[] items;
        }
    }
}
