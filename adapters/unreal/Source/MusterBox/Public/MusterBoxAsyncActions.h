// MusterBoxAsyncActions.h — Blueprint async nodes (BlueprintAsyncActionBase).
//
// Exposes the blocking SDK calls as event-driven Blueprint nodes with
// Success/Failure output pins. No native pointers reach Blueprint.
#pragma once

#include "CoreMinimal.h"
#include "Kismet/BlueprintAsyncActionBase.h"
#include "MusterBoxTypes.h"
#include "MusterBoxAsyncActions.generated.h"

class UMusterBoxSubsystem;

// Common error capture for every async node. The subsystem raises OnError
// before the completion delegate; each node binds this UFUNCTION (dynamic
// delegates require UFUNCTIONs, not lambdas) and replays the real FFI detail
// on its Failure pin.
UCLASS(Abstract)
class MUSTERBOX_API UMusterBoxAsyncActionBase : public UBlueprintAsyncActionBase
{
	GENERATED_BODY()

public:
	void BindErrorCapture(UMusterBoxSubsystem* Subsystem);

protected:
	FMusterBoxError PendingError;
	bool bCapturedError = false;

private:
	UFUNCTION()
	void OnAsyncError(const FMusterBoxError& Error);
};

UCLASS()
class MUSTERBOX_API UMusterBoxAsyncAuthenticate : public UMusterBoxAsyncActionBase
{
	GENERATED_BODY()

public:
	UFUNCTION(BlueprintCallable, Category = "MusterBox|Async",
		meta = (BlueprintInternalUseOnly = "true", WorldContext = "WorldContextObject"))
	static UMusterBoxAsyncAuthenticate* AsyncAuthenticate(
		const UObject* WorldContextObject,
		const FString& Identifier,
		const FString& Password);

	UPROPERTY(BlueprintAssignable)
	FMusterBoxAuthResultDelegate Success;

	UPROPERTY(BlueprintAssignable)
	FMusterBoxErrorDelegate Failure;

	virtual void Activate() override;

private:
	TWeakObjectPtr<const UObject> WorldContextObject;
	FString Identifier;
	FString Password;

	UFUNCTION()
	void OnAuthDone(bool bSuccess, const FString& SessionId);
};

UCLASS()
class MUSTERBOX_API UMusterBoxAsyncRefreshSession : public UMusterBoxAsyncActionBase
{
	GENERATED_BODY()

public:
	// Fires the Success pin with true when the SDK refreshed the access token,
	// false when nothing was needed. The Failure pin fires when the SDK rejected
	// the refresh call outright.
	UFUNCTION(BlueprintCallable, Category = "MusterBox|Async",
		meta = (BlueprintInternalUseOnly = "true", WorldContext = "WorldContextObject"))
	static UMusterBoxAsyncRefreshSession* AsyncRefreshSession(const UObject* WorldContextObject);

	UPROPERTY(BlueprintAssignable)
	FMusterBoxBoolDelegate Success;

	UPROPERTY(BlueprintAssignable)
	FMusterBoxErrorDelegate Failure;

	virtual void Activate() override;

private:
	TWeakObjectPtr<const UObject> WorldContextObject;

	UFUNCTION()
	void OnRefreshDone(bool bRefreshed);
};

UCLASS()
class MUSTERBOX_API UMusterBoxAsyncPurchase : public UMusterBoxAsyncActionBase
{
	GENERATED_BODY()

public:
	// Runs one secure-purchase relay (request / verify / report) off the game
	// thread. Success carries the SDK outcome JSON; Failure carries the FFI
	// error (e.g. session not authenticated — the SDK never fabricates success).
	UFUNCTION(BlueprintCallable, Category = "MusterBox|Async",
		meta = (BlueprintInternalUseOnly = "true", WorldContext = "WorldContextObject"))
	static UMusterBoxAsyncPurchase* AsyncPurchase(const UObject* WorldContextObject,
		EMusterBoxPurchaseRelay Relay, const FString& RequestJson);

	UPROPERTY(BlueprintAssignable)
	FMusterBoxPurchaseResultDelegate Success;

	UPROPERTY(BlueprintAssignable)
	FMusterBoxErrorDelegate Failure;

	virtual void Activate() override;

private:
	TWeakObjectPtr<const UObject> WorldContextObject;
	EMusterBoxPurchaseRelay Relay = EMusterBoxPurchaseRelay::Request;
	FString RequestJson;

	UFUNCTION()
	void OnPurchaseDone(const FMusterBoxPurchaseResult& Result);
};

UCLASS()
class MUSTERBOX_API UMusterBoxAsyncLogout : public UMusterBoxAsyncActionBase
{
	GENERATED_BODY()

public:
	UFUNCTION(BlueprintCallable, Category = "MusterBox|Async",
		meta = (BlueprintInternalUseOnly = "true", WorldContext = "WorldContextObject"))
	static UMusterBoxAsyncLogout* AsyncLogout(const UObject* WorldContextObject);

	UPROPERTY(BlueprintAssignable)
	FMusterBoxSimpleDelegate Success;

	UPROPERTY(BlueprintAssignable)
	FMusterBoxErrorDelegate Failure;

	virtual void Activate() override;

private:
	TWeakObjectPtr<const UObject> WorldContextObject;

	UFUNCTION()
	void OnLogoutDone(bool bSuccess);
};
