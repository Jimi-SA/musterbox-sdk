# MusterBox Unreal — Basic Sample (`examples/unreal-basic/`)

Demonstrates the full adapter lifecycle: **Initialize → Start → Authenticate →
SubmitEvent → PollEvents → Logout → Shutdown**.

## What is here

```
examples/unreal-basic/
└── Source/DemoGame/
    ├── DemoGame.Build.cs          # module referencing the MusterBox plugin
    ├── Public/MusterBoxDemoActor.h
    └── Private/MusterBoxDemoActor.cpp
```

This is source only — it is meant to be copied into a real Unreal project
(creating `.uasset` maps cannot be done from this repository). No business
logic lives here; it only drives the adapter surface.

## Adding to a Unreal project (UE 5.3+)

1. Create a C++ project, then copy the **MusterBox** plugin into
   `YourProject/Plugins/MusterBox/` (or install to the engine's
   `Plugins/` folder).
2. Copy this `Source/DemoGame/` folder into your project's `Source/`.
3. Add the plugin to your project's `.uproject`:
   ```json
   {
     "FileVersion": 3,
     "Plugins": [ { "Name": "MusterBox", "Enabled": true } ]
   }
   ```
4. Install the native library (see `docs/unreal/INSTALL.md`) into
   `Plugins/MusterBox/ThirdParty/MusterBoxSDK/lib/<platform>/`.
5. Place an `AMusterBoxDemoActor` in a level (or use the Blueprint variant).

## Expected log output

```
LogTemp: MusterBox demo: SDK 1.0.0
LogMusterBox: MusterBox SDK created
LogMusterBox: MusterBox SDK started
LogMusterBox: Authenticated (session ...)
LogMusterBox: Logged out
LogMusterBox: MusterBox SDK shutdown + destroyed
```

Offline: `authenticate` reports the SDK's typed failure (no backend reachable)
and the demo proceeds to logout/shutdown, exercising the rejection path.

## Blueprint alternative

Bind to `UMusterBoxSubsystem` delegates (`OnEventReceived`, `OnAuthenticated`,
`OnError`) or use the `AsyncAuthenticate` node from the function library — the
surface is identical (see `docs/unreal/BLUEPRINT_GUIDE.md`).
