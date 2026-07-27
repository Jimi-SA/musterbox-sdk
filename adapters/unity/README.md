# Unity Adapter

## Status: NOT IMPLEMENTED

This directory will contain the Unity adapter for the MusterBox SDK.

The Unity adapter will be a thin wrapper that:

- Translates Unity C# types to/from C ABI types
- Handles Unity lifecycle callbacks (MonoBehaviour)
- Routes events between Unity's main thread and the SDK
- Provides Unity-friendly API surface

## Requirements

- Must not duplicate core SDK logic
- Must not contain authentication, retry, or protocol logic
- Must handle Unity's single-threaded model
- Must provide thread-safe event queue for main thread polling

See `docs/architecture/SDK_ARCHITECTURE_CONTRACT.md` for adapter responsibilities.
