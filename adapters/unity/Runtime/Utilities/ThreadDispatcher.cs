using System;
using System.Collections.Concurrent;
using UnityEngine;

namespace MusterBox.Utilities
{
    public class ThreadDispatcher : MonoBehaviour
    {
        private static ThreadDispatcher _instance;
        private static readonly ConcurrentQueue<Action> _actions = new ConcurrentQueue<Action>();

        public static void Initialize()
        {
            if (_instance == null)
            {
                GameObject go = new GameObject("MusterBoxThreadDispatcher");
                _instance = go.AddComponent<ThreadDispatcher>();
                DontDestroyOnLoad(go);
            }
        }

        public static void ExecuteOnMainThread(Action action)
        {
            if (action == null) return;
            _actions.Enqueue(action);
        }

        private void Awake()
        {
            if (_instance != null && _instance != this)
            {
                Destroy(gameObject);
                return;
            }
            _instance = this;
            DontDestroyOnLoad(gameObject);
        }

        private void Update()
        {
            while (_actions.TryDequeue(out Action action))
            {
                try
                {
                    action();
                }
                catch (Exception ex)
                {
                    Debug.LogError($"[MusterBox] Thread dispatch error: {ex.Message}");
                }
            }
        }
    }
}
