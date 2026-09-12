# Examples

## In this package

Four ready-to-copy sample module sources:

| Sample | Module | Demonstrates |
|---|---|---|
| `unreal-basic/` | `DemoGame` | Full lifecycle: Initialize → Start → Authenticate → SubmitEvent → PollEvents → Logout → Shutdown (`MusterBoxDemoActor`), plus the secure-purchase flow (`MusterBoxPurchaseDemoActor`) |
| `unreal-auth/` | `DemoGame` | Session lifecycle in depth: Authenticate → SessionStatus → RefreshSession → Logout via the async delegates (`MusterBoxAuthDemoActor`) |
| `unreal-events/` | `DemoGame` | Event submission + consumption through the delegate surface, incl. the lossless `OnEventReceived` catch-all (`MusterBoxEventsDemoActor`) |
| `unreal-purchases/` | `DemoGame` | The three async purchase relays: Request → Verify → Report (`MusterBoxPurchaseDemoActor`) |

Each sample:

```
Examples/<sample>/Source/DemoGame/
├── DemoGame.Build.cs
├── Public/MusterBox*DemoActor.h
└── Private/MusterBox*DemoActor.cpp
```

Drop a sample's `DemoGame/` folder into your project's `Source/`, add
`DemoGame` to the project module list in `YourProject.uproject`, and spawn the
sample's actor (`MusterBoxDemoActor`, `MusterBoxAuthDemoActor`,
`MusterBoxEventsDemoActor`, `MusterBoxPurchaseDemoActor`) in a level to run it.
Each sample's `README.md` has project-specific wiring notes.

## At the repository root

The full sample projects live at `examples/unreal-basic/`,
`examples/unreal-auth/`, `examples/unreal-events/`, and
`examples/unreal-purchases/` (each includes its own `README.md`). See
`examples/unreal-basic/README.md`.
