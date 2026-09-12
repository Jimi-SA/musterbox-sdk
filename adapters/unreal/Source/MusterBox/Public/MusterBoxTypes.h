// MusterBoxTypes.h — Blueprint-friendly types for the MusterBox adapter.
// These mirror the C ABI's JSON shapes and are pure data carriers; no logic.
#pragma once

#include "CoreMinimal.h"
#include "MusterBoxTypes.generated.h"

// Mirrors enum MusterBoxFfiResult in musterbox_ffi.h (ABI 1.2.0).
UENUM(BlueprintType)
enum class EMusterBoxNativeResult : uint8
{
	Ok = 0,
	Error = 1,
	NullHandle = 2,
	InvalidArgument = 3,
	PanicCaught = 4
};

// Mirrors musterbox_shutdown's shutdown_mode argument.
UENUM(BlueprintType)
enum class EMusterBoxShutdownMode : uint8
{
	Graceful = 0,
	Immediate = 1
};

// Which secure-purchase relay to invoke (ABI 1.2.0).
UENUM(BlueprintType)
enum class EMusterBoxPurchaseRelay : uint8
{
	Request = 0,
	Verify = 1,
	Report = 2
};

// A single SDK event as delivered by the polled outbox. Unity SdkEventParser
// parity: EventType carries the outer serde tag ({"Lifecycle":{...}} →
// "Lifecycle"); the inner `message` field (the real SDK tag, e.g.
// "session-authenticated") is surfaced separately as Message. PayloadJson is
// the raw event JSON, losslessly preserved.
USTRUCT(BlueprintType)
struct FMusterBoxEvent
{
	GENERATED_BODY()

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	FString EventType;

	// The SDK-emitted tag from the inner message/kind field (e.g.
	// "session-authenticated", "session-refreshed", "session-expired",
	// "session-logged-out", "sdk-started"). Empty for protocol-shaped events.
	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	FString Message;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	int64 TimestampMs = 0;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	FString PayloadJson;
};

// A non-OK result surfaced from the C ABI. Code/message come straight from the
// FFI status; the adapter does not classify them.
USTRUCT(BlueprintType)
struct FMusterBoxError
{
	GENERATED_BODY()

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	uint32 Code = 0;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	FString Message;
};

// A Blueprint-readable projection of the SDK status JSON. The full JSON remains
// available via GetStatusJson(); this struct carries the fields the adapters
// (Unity/Godot) already surface.
USTRUCT(BlueprintType)
struct FMusterBoxStatus
{
	GENERATED_BODY()

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	FString State;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	bool bSessionAuthenticated = false;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	int32 QueueDepth = 0;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	int32 EventQueueDepth = 0;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	int64 UptimeMs = 0;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	FString PipelineStatus;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	FString RawJson;
};

// A Blueprint-readable projection of the SDK DiagnosticsSnapshot JSON
// (musterbox_get_diagnostics). Pure data carrier; the adapter does not derive
// any health conclusions from it.
USTRUCT(BlueprintType)
struct FMusterBoxDiagnostics
{
	GENERATED_BODY()

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	FString SdkVersion;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	FString ProtocolVersion;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	FString RuntimeMode;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	FString LifecycleState;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	FString HealthStatus;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	int32 CommandQueueCapacity = 0;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	int32 CommandQueueDepth = 0;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	int32 EventQueueCapacity = 0;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	int32 EventQueueDepth = 0;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	int32 WorkerCount = 0;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	int32 WorkersRunning = 0;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	int32 WorkersFailed = 0;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	int64 RestartCount = 0;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	int64 PanicCount = 0;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	FString LastFailureCode;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	int64 StartedAtMs = 0;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	int64 UptimeMs = 0;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	bool bCancellationRequested = false;
};

// A Blueprint-readable projection of the SDK session-status JSON
// (musterbox_get_session_status, ABI 1.2.0). No token material is ever
// surfaced: only the boolean flags, game id, and session id (ADR-082).
USTRUCT(BlueprintType)
struct FMusterBoxSessionStatus
{
	GENERATED_BODY()

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	bool bAuthenticated = false;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	bool bHasValidToken = false;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	FString GameId;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	FString SessionId;
};

// Purchase-domain event relayed from the SDK pipeline. SDK owns the purchase
// flow (ADR-080/083); the adapter only forwards the tag + JSON.
USTRUCT(BlueprintType)
struct FMusterBoxPurchaseEvent
{
	GENERATED_BODY()

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	FString EventType;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	FString PayloadJson;
};

// Outcome of a purchase relay call (musterbox_purchase_request / _verify /
// _report, ABI 1.2.0). bOk is true when the SDK accepted the call and Json
// holds the SDK's outcome JSON (Ready/Blocked, Valid/WrongPin/Failed, or
// {"reported":true}). On failure Error carries the FFI detail.
USTRUCT(BlueprintType)
struct FMusterBoxPurchaseResult
{
	GENERATED_BODY()

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	bool bOk = false;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	FString Json;

	UPROPERTY(BlueprintReadOnly, Category = "MusterBox")
	FMusterBoxError Error;
};

// Blueprint-visible dynamic multicast delegates shared by the subsystem and
// the Blueprint async nodes. Declared here (after the structs, not in
// MusterBoxSubsystem.h) so MusterBoxAsyncActions.h stays self-contained and
// every parameter type is already defined.
DECLARE_DYNAMIC_MULTICAST_DELEGATE(FMusterBoxSimpleDelegate);
DECLARE_DYNAMIC_MULTICAST_DELEGATE_OneParam(FMusterBoxBoolDelegate, bool, bAuthenticated);
DECLARE_DYNAMIC_MULTICAST_DELEGATE_OneParam(FMusterBoxEventDelegate, const FMusterBoxEvent&, Event);
DECLARE_DYNAMIC_MULTICAST_DELEGATE_OneParam(FMusterBoxErrorDelegate, const FMusterBoxError&, Error);
DECLARE_DYNAMIC_MULTICAST_DELEGATE_OneParam(FMusterBoxStatusDelegate, const FMusterBoxStatus&, Status);
DECLARE_DYNAMIC_MULTICAST_DELEGATE_OneParam(FMusterBoxPurchaseDelegate, const FMusterBoxPurchaseEvent&, Purchase);
DECLARE_DYNAMIC_MULTICAST_DELEGATE_OneParam(FMusterBoxPurchaseResultDelegate, const FMusterBoxPurchaseResult&, Result);
DECLARE_DYNAMIC_MULTICAST_DELEGATE_TwoParams(FMusterBoxAuthResultDelegate, bool, bSuccess, const FString&, SessionId);
