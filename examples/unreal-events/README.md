# MusterBox Unreal — Events Sample (`examples/unreal-events/`)

Demonstrates event submission and consumption: **Initialize → Start →
SubmitEvent**, with every SDK event delivered through the delegate surface.
`OnEventReceived` is the lossless catch-all; session/status tags additionally
raise purpose-built delegates.

The SDK owns event sequencing, batching, and delivery (ADR-025). The adapter
drains the outbox on the game thread each frame and forwards — no polling
logic lives in game code.

## What is here

```
examples/unreal-events/
└── Source/DemoGame/
    ├── DemoGame.Build.cs                  # module referencing the MusterBox plugin
    ├── Public/MusterBoxEventsDemoActor.h
    └── Private/MusterBoxEventsDemoActor.cpp
```

This is source only — copy it into a real Unreal project.

## What it demonstrates

1. **Automatic drain** — the ticker polls `musterbox_poll_event` each frame;
   `OnEventReceived` fires for every SDK event (`FMusterBoxEvent` with
   `EventType`, `Message`, `TimestampMs`, `PayloadJson`).
2. **Submission** — `SubmitEvent(EventType, PayloadBytes)` enqueues into the
   SDK and returns the assigned event id.
3. **Purpose-built delegates** — `OnSessionChanged`, `OnStatusUpdated`,
   `OnError`, plus (not bound here) `OnSdkInitialized/Started/Stopped`,
   `OnSessionRefreshed`, `OnPurchaseEvent`, `OnPurchaseResult`.
4. **Lossless passthrough** — unknown/future tags still arrive via
   `OnEventReceived`.

## Adding to a Unreal project (UE 5.3+)

1. Create a C++ project and copy the **MusterBox** plugin into
   `YourProject/Plugins/MusterBox/` (or the engine's `Plugins/` folder).
2. Copy this `Source/DemoGame/` folder into your project's `Source/`.
3. Add the plugin to your project's `.uproject`:
   ```json
   {
     "FileVersion": 3,
     "Plugins": [ { "Name": "MusterBox", "Enabled": true } ]
   }
   ```
4. Place an `AMusterBoxEventsDemoActor` in a level and press Play.

## Blueprint equivalent

Bind the subsystem's `Assignable` delegates (event nodes) in a Blueprint, or use
`Submit Event` from the function library. See `docs/unreal/EVENTS.md`.
