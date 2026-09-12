using System;

namespace MusterBox
{
    [Serializable]
    public class SdkEvent
    {
        public string type;
        public long timestamp_ms;
        public string payload;
    }

    [Serializable]
    public class SdkError
    {
        public uint Code;
        public string Message;
    }

    [Serializable]
    public class PlayerContext
    {
        public string playerId;
        public string displayName;
        public string platform;
    }
}
