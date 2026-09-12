// MusterBoxSubsystem.h — GameInstance subsystem + game-thread ticker.
//
// Owns the single SDK handle per GameInstance. All SDK-facing state lives in
// the SDK core; the subsystem holds only the handle and an initialized flag
// (ADR-088 Layer 3). The outbox is drained exclusively in Tick (game thread),
// so no UObject is ever touched off the game thread.
#pragma once

#include "CoreMinimal.h"
#include "Subsystems/GameInstanceSubsystem.h"
#include "Tickable.h"
#include "MusterBoxTypes.h"
#include "MusterBoxSubsystem.generated.h"

#include <atomic>

UCLASS()
class MUSTERBOX_API UMusterBoxSubsystem : public UGameInstanceSubsystem, public FTickableGameObject
{
	GENERATED_BODY()

public:
	// ── Events (raised on the game thread) ───────────────────────────────────
	UPROPERTY(BlueprintAssignable, Category = "MusterBox")
	FMusterBoxSimpleDelegate OnSdkInitialized;

	UPROPERTY(BlueprintAssignable, Category = "MusterBox")
	FMusterBoxSimpleDelegate OnSdkStarted;

	UPROPERTY(BlueprintAssignable, Category = "MusterBox")
	FMusterBoxSimpleDelegate OnSdkStopped;

	UPROPERTY(BlueprintAssignable, Category = "MusterBox")
	FMusterBoxBoolDelegate OnSessionChanged;

	// true when the SDK refreshed the access token, false when it expired and
	// re-authentication is required (raised from the "session-refreshed" /
	// "session-expired" event tags).
	UPROPERTY(BlueprintAssignable, Category = "MusterBox")
	FMusterBoxBoolDelegate OnSessionRefreshed;

	UPROPERTY(BlueprintAssignable, Category = "MusterBox")
	FMusterBoxEventDelegate OnEventReceived;

	UPROPERTY(BlueprintAssignable, Category = "MusterBox")
	FMusterBoxStatusDelegate OnStatusUpdated;

	UPROPERTY(BlueprintAssignable, Category = "MusterBox")
	FMusterBoxErrorDelegate OnError;

	UPROPERTY(BlueprintAssignable, Category = "MusterBox")
	FMusterBoxPurchaseDelegate OnPurchaseEvent;

	// Fired when an asynchronous purchase relay call completes. Result holds the
	// SDK's outcome JSON (Ready/Blocked, Valid/WrongPin/Failed, {"reported":true}).
	UPROPERTY(BlueprintAssignable, Category = "MusterBox")
	FMusterBoxPurchaseResultDelegate OnPurchaseResult;

	// ── Lifecycle ────────────────────────────────────────────────────────────
	UFUNCTION(BlueprintCallable, Category = "MusterBox")
	bool Initialize(const FString& ConfigJson);

	UFUNCTION(BlueprintCallable, Category = "MusterBox")
	bool Start();

	UFUNCTION(BlueprintCallable, Category = "MusterBox")
	bool Shutdown(EMusterBoxShutdownMode Mode = EMusterBoxShutdownMode::Graceful);

	UFUNCTION(BlueprintPure, Category = "MusterBox")
	bool IsAvailable() const;   // module loaded + ABI gated

	UFUNCTION(BlueprintPure, Category = "MusterBox")
	bool IsInitialized() const;

	// ── Session ──────────────────────────────────────────────────────────────
	// Asynchronous: result is delivered via OnAuthenticatedAsync or the
	// BlueprintAsyncAction node; never blocks the game thread.
	UFUNCTION(BlueprintCallable, Category = "MusterBox")
	void Authenticate(const FString& Identifier, const FString& Password);

	UPROPERTY(BlueprintAssignable, Category = "MusterBox")
	FMusterBoxAuthResultDelegate OnAuthenticated;

	// Asynchronous (server-side revocation is a network call): completion is
	// signaled via OnLogoutComplete and OnSessionChanged(false). Errors surface
	// via OnError; local session state is always cleared (SDK semantics).
	UFUNCTION(BlueprintCallable, Category = "MusterBox")
	void Logout();

	UPROPERTY(BlueprintAssignable, Category = "MusterBox")
	FMusterBoxBoolDelegate OnLogoutComplete;

	// Asynchronous: never blocks the game thread. Result is delivered via
	// OnSessionRefreshed (true = refreshed, false = expired / nothing to do).
	UFUNCTION(BlueprintCallable, Category = "MusterBox")
	void RefreshSession();

	// SDK session state (no token material crosses the boundary; ADR-082).
	UFUNCTION(BlueprintPure, Category = "MusterBox")
	FMusterBoxSessionStatus GetSessionStatus() const;

	UFUNCTION(BlueprintPure, Category = "MusterBox")
	FString GetSessionStatusJson() const;

	// ── Secure purchases ─────────────────────────────────────────────────────
	// Asynchronous (never block the game thread): the SDK owns pre-flight and
	// the endpoint contract; the adapter relays request JSON in and outcome
	// JSON out (ADR-080/083). Results arrive via OnPurchaseResult.
	UFUNCTION(BlueprintCallable, Category = "MusterBox")
	void PurchaseRequest(const FString& RequestJson);

	UFUNCTION(BlueprintCallable, Category = "MusterBox")
	void PurchaseVerify(const FString& VerifyJson);

	UFUNCTION(BlueprintCallable, Category = "MusterBox")
	void PurchaseReport(const FString& ReportJson);

	// ── Events ───────────────────────────────────────────────────────────────
	UFUNCTION(BlueprintCallable, Category = "MusterBox")
	FString SubmitEvent(const FString& EventType, const TArray<uint8>& Payload);

	UFUNCTION(BlueprintCallable, Category = "MusterBox")
	int32 PollEvents(int32 MaxEvents);

	// ── Status / diagnostics ─────────────────────────────────────────────────
	UFUNCTION(BlueprintPure, Category = "MusterBox")
	FString GetStatusJson() const;

	UFUNCTION(BlueprintPure, Category = "MusterBox")
	FMusterBoxStatus GetStatus() const;

	UFUNCTION(BlueprintPure, Category = "MusterBox")
	FString GetDiagnosticsJson() const;

	UFUNCTION(BlueprintPure, Category = "MusterBox")
	FMusterBoxDiagnostics GetDiagnostics() const;

	UFUNCTION(BlueprintPure, Category = "MusterBox")
	FString GetSDKVersion() const;

	// ── FTickableGameObject ──────────────────────────────────────────────────
	virtual void Tick(float DeltaTime) override;
	virtual bool IsTickable() const override;
	virtual TStatId GetStatId() const override;

	// ── USubsystem ───────────────────────────────────────────────────────────
	virtual void Initialize(FSubsystemCollectionBase& Collection) override;
	virtual void Deinitialize() override;

private:
	// FFI error detail for the last call on the game thread.
	void RaiseErrorFromLast();

	// Translate a single tagged SDK event JSON into FMusterBoxEvent + relay.
	void DispatchEventJson(const FString& EventJson);

	// Pending async result (plain struct — safe to move across threads).
	struct FPendingAuthResult
	{
		bool bSuccess = false;
		FString SessionId;
		FString ErrorMessage;
		uint32 ErrorCode = 0;
	};

	// Refresh result: bRefreshed is true when the SDK actually refreshed the
	// token; bError is true when the refresh call itself failed.
	struct FPendingRefreshResult
	{
		bool bRefreshed = false;
		bool bError = false;
		FString ErrorMessage;
		uint32 ErrorCode = 0;
	};

	// Purchase relay result (worker thread).
	struct FPendingPurchaseResult
	{
		bool bOk = false;
		FString Json;
		FMusterBoxError Error;
	};

	// Logout result (worker thread).
	struct FPendingLogoutResult
	{
		bool bSuccess = false;
		FString ErrorMessage;
		uint32 ErrorCode = 0;
	};

	void OnAuthWorkerDone(FPendingAuthResult Result);
	void OnRefreshWorkerDone(FPendingRefreshResult Result);
	void OnPurchaseWorkerDone(FPendingPurchaseResult Result);
	void OnLogoutWorkerDone(FPendingLogoutResult Result);

	// Runs one purchase relay call on a worker thread (plain data only).
	static void RunPurchaseRelay(void* Handle, const FString& RequestJson,
		EMusterBoxNativeResult(*Call)(void*, const FString&, FString&),
		FPendingPurchaseResult& Out);

	// In-flight worker bookkeeping. Workers use the raw SdkHandle, so the
	// handle must outlive every worker: DestroySdk() waits for the counter to
	// reach zero (bounded) before freeing the SDK.
	void StartAsyncOp();
	void FinishAsyncOp();
	void WaitForAsyncOps(int32 MaxWaitMs = 30000); // bounded wait for workers
	void DestroySdk(); // bounded wait, then destroy+reset state

	void* SdkHandle = nullptr;
	bool bInitialized = false;
	bool bStarted = false;
	std::atomic<int32> AsyncOpsInFlight{ 0 };
	TArray<FPendingAuthResult> PendingAuthResults;       // game-thread only
	TArray<FPendingRefreshResult> PendingRefreshResults; // game-thread only
	TArray<FPendingPurchaseResult> PendingPurchaseResults; // game-thread only
	TArray<FPendingLogoutResult> PendingLogoutResults;   // game-thread only

	uint32 DiagnosticsPollTicks = 0;
};
