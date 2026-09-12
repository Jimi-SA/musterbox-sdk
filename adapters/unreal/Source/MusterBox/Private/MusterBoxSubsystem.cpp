// MusterBoxSubsystem.cpp
#include "MusterBoxSubsystem.h"
#include "MusterBoxModule.h"
#include "MusterBoxNative.h"

#include "Async/Async.h"
#include "Dom/JsonObject.h"
#include "Serialization/JsonSerializer.h"

namespace
{
	constexpr uint32 MBX_POLL_BATCH = 32;
	constexpr uint32 MBX_DIAGNOSTICS_EVERY_TICKS = 600; // ~10s at 60fps
} // namespace

void UMusterBoxSubsystem::Initialize(FSubsystemCollectionBase& Collection)
{
	Super::Initialize(Collection);
	UE_LOG(LogMusterBox, Verbose, TEXT("MusterBox subsystem initialized"));
}

void UMusterBoxSubsystem::Deinitialize()
{
	DestroySdk();
	UE_LOG(LogMusterBox, Log, TEXT("MusterBox subsystem deinitialized; SDK destroyed"));
}

bool UMusterBoxSubsystem::IsAvailable() const
{
	return FMusterBoxModule::IsSdkRuntimeAvailable();
}

bool UMusterBoxSubsystem::IsInitialized() const
{
	return bInitialized;
}

bool UMusterBoxSubsystem::Initialize(const FString& ConfigJson)
{
	if (bInitialized)
	{
		UE_LOG(LogMusterBox, Warning, TEXT("Initialize called twice; ignoring"));
		return false;
	}
	if (!IsAvailable())
	{
		UE_LOG(LogMusterBox, Error, TEXT("Cannot initialize: MusterBox runtime unavailable or ABI-mismatched"));
		FMusterBoxError Error{ 0, TEXT("runtime unavailable") };
		OnError.Broadcast(Error);
		return false;
	}

	void* Handle = nullptr;
	const EMusterBoxNativeResult Result = MusterBoxNative::Create(ConfigJson, Handle);
	if (Result != EMusterBoxNativeResult::Ok || Handle == nullptr)
	{
		UE_LOG(LogMusterBox, Error, TEXT("musterbox_create failed (result=%d code=%u: %s)"),
			(int32)Result, MusterBoxNative::LastErrorCode(), *MusterBoxNative::LastErrorMessage());
		RaiseErrorFromLast();
		return false;
	}

	SdkHandle = Handle;
	bInitialized = true;
	UE_LOG(LogMusterBox, Log, TEXT("MusterBox SDK created"));
	OnSdkInitialized.Broadcast();
	return true;
}

bool UMusterBoxSubsystem::Start()
{
	if (!bInitialized)
	{
		UE_LOG(LogMusterBox, Warning, TEXT("Start called before Initialize"));
		return false;
	}
	const EMusterBoxNativeResult Result = MusterBoxNative::Start(SdkHandle);
	if (Result != EMusterBoxNativeResult::Ok)
	{
		UE_LOG(LogMusterBox, Error, TEXT("musterbox_start failed (code=%u: %s)"),
			MusterBoxNative::LastErrorCode(), *MusterBoxNative::LastErrorMessage());
		RaiseErrorFromLast();
		return false;
	}
	bStarted = true;
	UE_LOG(LogMusterBox, Log, TEXT("MusterBox SDK started"));
	OnSdkStarted.Broadcast();
	return true;
}

bool UMusterBoxSubsystem::Shutdown(EMusterBoxShutdownMode Mode)
{
	if (SdkHandle == nullptr)
	{
		return false; // idempotent
	}
	if (bStarted)
	{
		// A graceful SDK shutdown flushes the pipeline; workers must be done
		// with the handle before we either flush or free it, so wait for the
		// in-flight workers first (they never touch the game thread).
		WaitForAsyncOps();
		MusterBoxNative::Shutdown(SdkHandle, static_cast<uint32>(Mode));
		bStarted = false;
	}
	DestroySdk();
	UE_LOG(LogMusterBox, Log, TEXT("MusterBox SDK shutdown + destroyed"));
	OnSdkStopped.Broadcast();
	return true;
}

void UMusterBoxSubsystem::StartAsyncOp()
{
	AsyncOpsInFlight.fetch_add(1, std::memory_order_relaxed);
}

void UMusterBoxSubsystem::FinishAsyncOp()
{
	AsyncOpsInFlight.fetch_sub(1, std::memory_order_release);
}

void UMusterBoxSubsystem::WaitForAsyncOps(int32 MaxWaitMs)
{
	// Workers hold the raw SdkHandle; freeing it while one is in flight is a
	// use-after-free. Wait (bounded) for in-flight workers to finish — they do
	// not need the game thread, so this converges.
	int32 WaitedMs = 0;
	while (AsyncOpsInFlight.load(std::memory_order_acquire) > 0 && WaitedMs < MaxWaitMs)
	{
		FPlatformProcess::Sleep(0.005f);
		WaitedMs += 5;
	}
	const int32 Remaining = AsyncOpsInFlight.load(std::memory_order_acquire);
	if (Remaining > 0)
	{
		UE_LOG(LogMusterBox, Error,
			TEXT("Async ops still in flight (%d) after %d ms; freeing the handle anyway (possible crash)"),
			Remaining, WaitedMs);
	}
}

void UMusterBoxSubsystem::DestroySdk()
{
	WaitForAsyncOps();
	// New dispatches are refused once bInitialized is cleared below.

	if (SdkHandle != nullptr)
	{
		MusterBoxNative::Destroy(SdkHandle);
		SdkHandle = nullptr;
	}
	bInitialized = false;
	bStarted = false;
	PendingAuthResults.Reset();
	PendingRefreshResults.Reset();
	PendingPurchaseResults.Reset();
	PendingLogoutResults.Reset();
}

void UMusterBoxSubsystem::Authenticate(const FString& Identifier, const FString& Password)
{
	if (!bInitialized)
	{
		UE_LOG(LogMusterBox, Warning, TEXT("Authenticate called before Initialize"));
		FMusterBoxError Error{ 0, TEXT("not initialized") };
		OnError.Broadcast(Error);
		return;
	}

	void* Handle = SdkHandle; // captured for the worker (handle is stable while initialized)

	StartAsyncOp();
	// Blocking (network) call -> worker thread; result marshals back via the
	// game-thread queue and is drained in Tick() (Unity ThreadDispatcher model).
	// `this` is captured only to touch the thread-safe in-flight counter; no
	// UObject member is accessed off the game thread, and the subsystem is a
	// GameInstance subsystem whose lifetime outlives every worker (DestroySdk
	// waits for the counter to drain before the handle is freed).
	Async(EAsyncExecution::ThreadPool,
		[this, Handle, Identifier, Password]() -> FPendingAuthResult
		{
			FPendingAuthResult Out;
			FString SessionId;
			const EMusterBoxNativeResult Result =
				MusterBoxNative::Authenticate(Handle, Identifier, Password, SessionId);
			Out.bSuccess = (Result == EMusterBoxNativeResult::Ok);
			Out.SessionId = SessionId;
			Out.ErrorCode = MusterBoxNative::LastErrorCode();
			Out.ErrorMessage = MusterBoxNative::LastErrorMessage();
			FinishAsyncOp();
			return Out;
		},
		nullptr,
		[this](FPendingAuthResult Result)
		{
			AsyncTask(ENamedThreads::GameThread, [this, Result = MoveTemp(Result)]()
			{
				if (!IsValid(this))
				{
					return;
				}
				PendingAuthResults.Add(MoveTemp(Result));
			});
		});
}

void UMusterBoxSubsystem::OnAuthWorkerDone(FPendingAuthResult Result)
{
	if (Result.bSuccess)
	{
		UE_LOG(LogMusterBox, Log, TEXT("Authenticated (session %s)"), *Result.SessionId);
		OnSessionChanged.Broadcast(true);
	}
	else
	{
		UE_LOG(LogMusterBox, Warning, TEXT("Authenticate failed (code=%u: %s)"),
			Result.ErrorCode, *Result.ErrorMessage);
		FMusterBoxError Error{ Result.ErrorCode, Result.ErrorMessage };
		OnError.Broadcast(Error);
		OnSessionChanged.Broadcast(false);
	}
	OnAuthenticated.Broadcast(Result.bSuccess, Result.SessionId);
}

void UMusterBoxSubsystem::RefreshSession()
{
	if (!bInitialized)
	{
		UE_LOG(LogMusterBox, Warning, TEXT("RefreshSession called before Initialize"));
		FMusterBoxError Error{ 0, TEXT("not initialized") };
		OnError.Broadcast(Error);
		return;
	}

	void* Handle = SdkHandle; // stable while initialized; see Authenticate

	StartAsyncOp();
	Async(EAsyncExecution::ThreadPool,
		[this, Handle]() -> FPendingRefreshResult
		{
			FPendingRefreshResult Out;
			FString Json;
			const EMusterBoxNativeResult Result =
				MusterBoxNative::RefreshSession(Handle, Json);
			Out.bError = (Result != EMusterBoxNativeResult::Ok);
			if (Out.bError)
			{
				Out.ErrorCode = MusterBoxNative::LastErrorCode();
				Out.ErrorMessage = MusterBoxNative::LastErrorMessage();
				FinishAsyncOp();
				return Out;
			}
			// {"refreshed":bool} — the SDK owns the decision (ADR-081).
			TSharedPtr<FJsonObject> Root;
			if (FJsonSerializer::Deserialize(TJsonReaderFactory<TCHAR>::Create(Json), Root) &&
				Root.IsValid())
			{
				Out.bRefreshed = Root->GetBoolField(TEXT("refreshed"));
			}
			FinishAsyncOp();
			return Out;
		},
		nullptr,
		[this](FPendingRefreshResult Result)
		{
			AsyncTask(ENamedThreads::GameThread, [this, Result = MoveTemp(Result)]()
			{
				if (!IsValid(this))
				{
					return;
				}
				PendingRefreshResults.Add(MoveTemp(Result));
			});
		});
}

void UMusterBoxSubsystem::OnRefreshWorkerDone(FPendingRefreshResult Result)
{
	if (Result.bError)
	{
		UE_LOG(LogMusterBox, Warning, TEXT("RefreshSession failed (code=%u: %s)"),
			Result.ErrorCode, *Result.ErrorMessage);
		FMusterBoxError Error{ Result.ErrorCode, Result.ErrorMessage };
		OnError.Broadcast(Error);
		// Also complete any pending async node honestly: "not refreshed".
		OnSessionRefreshed.Broadcast(false);
		return;
	}
	UE_LOG(LogMusterBox, Log, TEXT("Session refresh %s"),
		Result.bRefreshed ? TEXT("performed") : TEXT("not needed"));
	OnSessionRefreshed.Broadcast(Result.bRefreshed);
}

// Shared worker for the three purchase relays. Runs the (network) call off the
// game thread; only plain data is moved back.
void UMusterBoxSubsystem::RunPurchaseRelay(void* Handle, const FString& RequestJson,
	EMusterBoxNativeResult(*Call)(void*, const FString&, FString&),
	FPendingPurchaseResult& Out)
{
	FString Json;
	const EMusterBoxNativeResult Result = Call(Handle, RequestJson, Json);
	if (Result == EMusterBoxNativeResult::Ok)
	{
		Out.bOk = true;
		Out.Json = Json;
	}
	else
	{
		Out.Error.Code = MusterBoxNative::LastErrorCode();
		Out.Error.Message = MusterBoxNative::LastErrorMessage();
	}
}

void UMusterBoxSubsystem::PurchaseRequest(const FString& RequestJson)
{
	if (!bInitialized)
	{
		FMusterBoxError Error{ 0, TEXT("not initialized") };
		OnError.Broadcast(Error);
		return;
	}
	StartAsyncOp();
	Async(EAsyncExecution::ThreadPool,
		[this, Handle = SdkHandle, RequestJson]() -> FPendingPurchaseResult
		{
			FPendingPurchaseResult Out;
			RunPurchaseRelay(Handle, RequestJson, &MusterBoxNative::PurchaseRequest, Out);
			FinishAsyncOp();
			return Out;
		},
		nullptr,
		[this](FPendingPurchaseResult Result)
		{
			AsyncTask(ENamedThreads::GameThread, [this, Result = MoveTemp(Result)]()
			{
				if (!IsValid(this))
				{
					return;
				}
				PendingPurchaseResults.Add(MoveTemp(Result));
			});
		});
}

void UMusterBoxSubsystem::PurchaseVerify(const FString& VerifyJson)
{
	if (!bInitialized)
	{
		FMusterBoxError Error{ 0, TEXT("not initialized") };
		OnError.Broadcast(Error);
		return;
	}
	StartAsyncOp();
	Async(EAsyncExecution::ThreadPool,
		[this, Handle = SdkHandle, VerifyJson]() -> FPendingPurchaseResult
		{
			FPendingPurchaseResult Out;
			RunPurchaseRelay(Handle, VerifyJson, &MusterBoxNative::PurchaseVerify, Out);
			FinishAsyncOp();
			return Out;
		},
		nullptr,
		[this](FPendingPurchaseResult Result)
		{
			AsyncTask(ENamedThreads::GameThread, [this, Result = MoveTemp(Result)]()
			{
				if (!IsValid(this))
				{
					return;
				}
				PendingPurchaseResults.Add(MoveTemp(Result));
			});
		});
}

void UMusterBoxSubsystem::PurchaseReport(const FString& ReportJson)
{
	if (!bInitialized)
	{
		FMusterBoxError Error{ 0, TEXT("not initialized") };
		OnError.Broadcast(Error);
		return;
	}
	StartAsyncOp();
	Async(EAsyncExecution::ThreadPool,
		[this, Handle = SdkHandle, ReportJson]() -> FPendingPurchaseResult
		{
			FPendingPurchaseResult Out;
			RunPurchaseRelay(Handle, ReportJson, &MusterBoxNative::PurchaseReport, Out);
			FinishAsyncOp();
			return Out;
		},
		nullptr,
		[this](FPendingPurchaseResult Result)
		{
			AsyncTask(ENamedThreads::GameThread, [this, Result = MoveTemp(Result)]()
			{
				if (!IsValid(this))
				{
					return;
				}
				PendingPurchaseResults.Add(MoveTemp(Result));
			});
		});
}

void UMusterBoxSubsystem::OnPurchaseWorkerDone(FPendingPurchaseResult Result)
{
	if (Result.bOk)
	{
		// Result payload may include verified purchase details; keep it out of
		// normal verbosity logs (P6 hardening).
		UE_LOG(LogMusterBox, VeryVerbose, TEXT("Purchase relay OK: %s"), *Result.Json);
	}
	else
	{
		UE_LOG(LogMusterBox, Warning, TEXT("Purchase relay failed (code=%u: %s)"),
			Result.Error.Code, *Result.Error.Message);
		OnError.Broadcast(Result.Error);
	}
	OnPurchaseResult.Broadcast(Result);
}

FMusterBoxSessionStatus UMusterBoxSubsystem::GetSessionStatus() const
{
	FMusterBoxSessionStatus Out;
	TSharedPtr<FJsonObject> Root;
	if (!FJsonSerializer::Deserialize(
		TJsonReaderFactory<TCHAR>::Create(GetSessionStatusJson()), Root) || !Root.IsValid())
	{
		return Out;
	}
	Out.bAuthenticated = Root->GetBoolField(TEXT("authenticated"));
	Out.bHasValidToken = Root->GetBoolField(TEXT("has_valid_token"));
	Out.GameId = Root->GetStringField(TEXT("game_id"));
	Out.SessionId = Root->GetStringField(TEXT("session_id"));
	return Out;
}

FString UMusterBoxSubsystem::GetSessionStatusJson() const
{
	if (!bInitialized)
	{
		return FString();
	}
	FString Json;
	const EMusterBoxNativeResult Result = MusterBoxNative::GetSessionStatus(SdkHandle, Json);
	if (Result != EMusterBoxNativeResult::Ok)
	{
		UE_LOG(LogMusterBox, Warning, TEXT("get_session_status failed (code=%u: %s)"),
			MusterBoxNative::LastErrorCode(), *MusterBoxNative::LastErrorMessage());
	}
	return Json;
}

void UMusterBoxSubsystem::Logout()
{
	if (!bInitialized)
	{
		FMusterBoxError Error{ 0, TEXT("not initialized") };
		OnError.Broadcast(Error);
		return;
	}

	void* Handle = SdkHandle; // stable while initialized; see Authenticate

	StartAsyncOp();
	Async(EAsyncExecution::ThreadPool,
		[this, Handle]() -> FPendingLogoutResult
		{
			FPendingLogoutResult Out;
			const EMusterBoxNativeResult Result = MusterBoxNative::Logout(Handle);
			Out.bSuccess = (Result == EMusterBoxNativeResult::Ok);
			if (!Out.bSuccess)
			{
				Out.ErrorCode = MusterBoxNative::LastErrorCode();
				Out.ErrorMessage = MusterBoxNative::LastErrorMessage();
			}
			FinishAsyncOp();
			return Out;
		},
		nullptr,
		[this](FPendingLogoutResult Result)
		{
			AsyncTask(ENamedThreads::GameThread, [this, Result = MoveTemp(Result)]()
			{
				if (!IsValid(this))
				{
					return;
				}
				PendingLogoutResults.Add(MoveTemp(Result));
			});
		});
}

void UMusterBoxSubsystem::OnLogoutWorkerDone(FPendingLogoutResult Result)
{
	if (!Result.bSuccess)
	{
		UE_LOG(LogMusterBox, Warning, TEXT("Logout failed (code=%u: %s); local session still cleared"),
			Result.ErrorCode, *Result.ErrorMessage);
		FMusterBoxError Error{ Result.ErrorCode, Result.ErrorMessage };
		OnError.Broadcast(Error);
	}
	else
	{
		UE_LOG(LogMusterBox, Log, TEXT("Logged out"));
	}
	// SDK semantics: local session is cleared even when server-side revocation
	// fails, so the session always ends.
	OnSessionChanged.Broadcast(false);
	OnLogoutComplete.Broadcast(Result.bSuccess);
}

FString UMusterBoxSubsystem::SubmitEvent(const FString& EventType, const TArray<uint8>& Payload)
{
	if (!bInitialized)
	{
		return FString();
	}
	FString EventId;
	const EMusterBoxNativeResult Result =
		MusterBoxNative::SubmitEvent(SdkHandle, EventType, Payload, EventId);
	if (Result != EMusterBoxNativeResult::Ok)
	{
		RaiseErrorFromLast();
		return FString();
	}
	return EventId;
}

int32 UMusterBoxSubsystem::PollEvents(int32 MaxEvents)
{
	if (!bInitialized)
	{
		return 0;
	}
	FString EventsJson;
	const EMusterBoxNativeResult Result =
		MusterBoxNative::PollEvents(SdkHandle, FMath::Max(1u, (uint32)MaxEvents), EventsJson);
	if (Result != EMusterBoxNativeResult::Ok)
	{
		RaiseErrorFromLast();
		return 0;
	}

	// The SDK returns a JSON array of tagged events; dispatch each one.
	int32 Count = 0;
	TArray<TSharedPtr<FJsonValue>> Array;
	if (FJsonSerializer::Deserialize(TJsonReaderFactory<TCHAR>::Create(EventsJson), Array))
	{
		for (const TSharedPtr<FJsonValue>& Item : Array)
		{
			if (Item.IsValid() && Item->Type == EJson::Object)
			{
				FString ItemJson;
				const TSharedRef<TJsonWriter<TCHAR>> Writer =
					TJsonWriterFactory<TCHAR>::Create(&ItemJson);
				FJsonSerializer::Serialize(Item->AsObject().ToSharedRef(), Writer);
				Writer->Close();
				DispatchEventJson(ItemJson);
				++Count;
			}
		}
	}
	return Count;
}

FString UMusterBoxSubsystem::GetStatusJson() const
{
	if (!bInitialized)
	{
		return FString();
	}
	FString StatusJson;
	const EMusterBoxNativeResult Result = MusterBoxNative::GetStatus(SdkHandle, StatusJson);
	if (Result != EMusterBoxNativeResult::Ok)
	{
		UE_LOG(LogMusterBox, Warning, TEXT("get_status failed (code=%u)"),
			MusterBoxNative::LastErrorCode());
	}
	return StatusJson;
}

FMusterBoxStatus UMusterBoxSubsystem::GetStatus() const
{
	FMusterBoxStatus Out;
	const FString Json = GetStatusJson();
	Out.RawJson = Json;

	TSharedPtr<FJsonObject> Root;
	if (FJsonSerializer::Deserialize(TJsonReaderFactory<TCHAR>::Create(Json), Root) && Root.IsValid())
	{
		Out.State = Root->GetStringField(TEXT("lifecycle"));
		Out.bSessionAuthenticated = Root->GetBoolField(TEXT("session_authenticated"));
		Out.QueueDepth = Root->GetIntegerField(TEXT("queue_depth"));
		Out.EventQueueDepth = Root->GetIntegerField(TEXT("event_queue_depth"));
		Out.UptimeMs = Root->GetNumberField(TEXT("uptime_ms"));
		if (Root->HasTypedField<EJson::Object>(TEXT("pipeline_status")))
		{
			Out.PipelineStatus = TEXT("present");
		}
	}
	return Out;
}

FString UMusterBoxSubsystem::GetDiagnosticsJson() const
{
	if (!bInitialized)
	{
		return FString();
	}
	FString DiagnosticsJson;
	const EMusterBoxNativeResult Result = MusterBoxNative::GetDiagnostics(SdkHandle, DiagnosticsJson);
	if (Result != EMusterBoxNativeResult::Ok)
	{
		UE_LOG(LogMusterBox, Warning, TEXT("get_diagnostics failed (code=%u)"),
			MusterBoxNative::LastErrorCode());
	}
	return DiagnosticsJson;
}

FMusterBoxDiagnostics UMusterBoxSubsystem::GetDiagnostics() const
{
	FMusterBoxDiagnostics Out;
	TSharedPtr<FJsonObject> Root;
	if (!FJsonSerializer::Deserialize(
		TJsonReaderFactory<TCHAR>::Create(GetDiagnosticsJson()), Root) || !Root.IsValid())
	{
		return Out;
	}
	Out.SdkVersion = Root->GetStringField(TEXT("sdk_version"));
	Out.ProtocolVersion = Root->GetStringField(TEXT("protocol_version"));
	Out.RuntimeMode = Root->GetStringField(TEXT("runtime_mode"));
	Out.LifecycleState = Root->GetStringField(TEXT("lifecycle_state"));
	Out.HealthStatus = Root->GetStringField(TEXT("health_status"));
	Out.CommandQueueCapacity = Root->GetIntegerField(TEXT("command_queue_capacity"));
	Out.CommandQueueDepth = Root->GetIntegerField(TEXT("command_queue_depth"));
	Out.EventQueueCapacity = Root->GetIntegerField(TEXT("event_queue_capacity"));
	Out.EventQueueDepth = Root->GetIntegerField(TEXT("event_queue_depth"));
	Out.WorkerCount = Root->GetIntegerField(TEXT("worker_count"));
	Out.WorkersRunning = Root->GetIntegerField(TEXT("workers_running"));
	Out.WorkersFailed = Root->GetIntegerField(TEXT("workers_failed"));
	Out.RestartCount = Root->GetIntegerField(TEXT("restart_count"));
	Out.PanicCount = Root->GetIntegerField(TEXT("panic_count"));
	Out.LastFailureCode = Root->GetStringField(TEXT("last_failure_code"));
	Out.StartedAtMs = Root->GetIntegerField(TEXT("started_at_ms"));
	Out.UptimeMs = Root->GetIntegerField(TEXT("uptime_ms"));
	Out.bCancellationRequested = Root->GetBoolField(TEXT("cancellation_requested"));
	return Out;
}

FString UMusterBoxSubsystem::GetSDKVersion() const
{
	return MusterBoxNative::GetSDKVersion();
}

// ── Game-thread tick: the only place the outbox is drained ──────────────────

void UMusterBoxSubsystem::Tick(float /*DeltaTime*/)
{
	// 1. Deliver pending async results.
	if (PendingAuthResults.Num() > 0)
	{
		TArray<FPendingAuthResult> Batch = MoveTemp(PendingAuthResults);
		PendingAuthResults.Reset();
		for (FPendingAuthResult& Result : Batch)
		{
			OnAuthWorkerDone(MoveTemp(Result));
		}
	}
	if (PendingRefreshResults.Num() > 0)
	{
		TArray<FPendingRefreshResult> Batch = MoveTemp(PendingRefreshResults);
		PendingRefreshResults.Reset();
		for (FPendingRefreshResult& Result : Batch)
		{
			OnRefreshWorkerDone(MoveTemp(Result));
		}
	}
	if (PendingPurchaseResults.Num() > 0)
	{
		TArray<FPendingPurchaseResult> Batch = MoveTemp(PendingPurchaseResults);
		PendingPurchaseResults.Reset();
		for (FPendingPurchaseResult& Result : Batch)
		{
			OnPurchaseWorkerDone(MoveTemp(Result));
		}
	}
	if (PendingLogoutResults.Num() > 0)
	{
		TArray<FPendingLogoutResult> Batch = MoveTemp(PendingLogoutResults);
		PendingLogoutResults.Reset();
		for (FPendingLogoutResult& Result : Batch)
		{
			OnLogoutWorkerDone(MoveTemp(Result));
		}
	}

	if (!bInitialized)
	{
		return;
	}

	// 2. Drain the SDK event outbox (ADR-025: polling, never callbacks).
	FString EventJson;
	bool bHadEvent = false;
	while (MusterBoxNative::PollEvent(SdkHandle, EventJson, bHadEvent) ==
		EMusterBoxNativeResult::Ok && bHadEvent)
	{
		DispatchEventJson(EventJson);
	}

	// 3. Rate-limited status/diagnostics refresh.
	if (++DiagnosticsPollTicks >= MBX_DIAGNOSTICS_EVERY_TICKS)
	{
		DiagnosticsPollTicks = 0;
		FMusterBoxStatus Status = GetStatus();
		OnStatusUpdated.Broadcast(Status);
	}
}

bool UMusterBoxSubsystem::IsTickable() const
{
	return bInitialized; // only tick while an SDK instance exists
}

TStatId UMusterBoxSubsystem::GetStatId() const
{
	RETURN_QUICK_DECLARE_CYCLE_STAT(MusterBoxSubsystem, STATGROUP_Tickables);
}

// ── Private ─────────────────────────────────────────────────────────────────

void UMusterBoxSubsystem::RaiseErrorFromLast()
{
	FMusterBoxError Error{ MusterBoxNative::LastErrorCode(), MusterBoxNative::LastErrorMessage() };
	OnError.Broadcast(Error);
}

void UMusterBoxSubsystem::DispatchEventJson(const FString& EventJson)
{
	TSharedPtr<FJsonObject> Root;
	if (!FJsonSerializer::Deserialize(TJsonReaderFactory<TCHAR>::Create(EventJson), Root) ||
		!Root.IsValid())
	{
		return;
	}

	// Every SDK event arrives through the FFI as an externally-tagged
	// {"Lifecycle":{"state":"event","message":"<tag>","timestamp_ms":N}} wrapper
	// (SdkEvent::Lifecycle in the Rust core). EventType keeps the outer serde
	// tag (Unity SdkEventParser parity); the real SDK tag rides in the inner
	// `message` field, which the adapter surfaces as Message and classifies on
	// for the session/purchase delegates (24B F2 fix — the 24A outer-tag
	// classification was dead code).
	FMusterBoxEvent Evt;
	Evt.PayloadJson = EventJson;
	for (const TPair<FString, TSharedPtr<FJsonValue>>& Field : Root->GetValues())
	{
		Evt.EventType = Field.Key;
		if (Field.Value.IsValid() && Field.Value->Type == EJson::Object)
		{
			TSharedPtr<FJsonObject> Inner = Field.Value->AsObject();
			if (Inner->HasField(TEXT("message")))
			{
				Evt.Message = Inner->GetStringField(TEXT("message"));
			}
			else if (Inner->HasField(TEXT("kind")))
			{
				Evt.Message = Inner->GetStringField(TEXT("kind"));
			}
			if (Inner->HasField(TEXT("timestamp_ms")))
			{
				Evt.TimestampMs = (int64)Inner->GetNumberField(TEXT("timestamp_ms"));
			}
		}
		break;
	}

	// Relay engine-agnostic SDK event tags as Unreal delegates. Unknown tags
	// still reach OnEventReceived so nothing is lost (Unity SdkEventParser
	// parity). The SDK owns the session semantics; the adapter only forwards.
	if (Evt.Message == TEXT("session-authenticated"))
	{
		OnSessionChanged.Broadcast(true);
	}
	else if (Evt.Message == TEXT("session-refreshed"))
	{
		OnSessionRefreshed.Broadcast(true);
	}
	else if (Evt.Message == TEXT("session-expired"))
	{
		OnSessionRefreshed.Broadcast(false);
		OnSessionChanged.Broadcast(false);
	}
	else if (Evt.Message == TEXT("session-logged-out"))
	{
		OnSessionChanged.Broadcast(false);
	}
	else if (Evt.Message.StartsWith(TEXT("purchase")))
	{
		FMusterBoxPurchaseEvent Purchase;
		Purchase.EventType = Evt.Message;
		Purchase.PayloadJson = Evt.PayloadJson;
		OnPurchaseEvent.Broadcast(Purchase);
	}

	OnEventReceived.Broadcast(Evt);
}
