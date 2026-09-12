// MusterBoxAsyncActions.cpp
#include "MusterBoxAsyncActions.h"
#include "MusterBoxFunctionLibrary.h"
#include "MusterBoxSubsystem.h"

namespace
{
	// The subsystem raises OnError before the completion delegate; the nodes
	// capture it via the base class and replay the real FFI detail on Failure.
	// Fall back to a stable generic message when no OnError was raised.
	FMusterBoxError ResolveError(const FMusterBoxError& Pending, bool bCaptured,
		const TCHAR* Fallback)
	{
		if (bCaptured)
		{
			return Pending;
		}
		return FMusterBoxError{ 0, Fallback };
	}
} // namespace

void UMusterBoxAsyncActionBase::BindErrorCapture(UMusterBoxSubsystem* Subsystem)
{
	Subsystem->OnError.AddUObject(this, &UMusterBoxAsyncActionBase::OnAsyncError);
}

void UMusterBoxAsyncActionBase::OnAsyncError(const FMusterBoxError& Error)
{
	PendingError = Error;
	bCapturedError = true;
}

UMusterBoxAsyncAuthenticate* UMusterBoxAsyncAuthenticate::AsyncAuthenticate(
	const UObject* WorldContextObject, const FString& Identifier, const FString& Password)
{
	UMusterBoxAsyncAuthenticate* Node = NewObject<UMusterBoxAsyncAuthenticate>();
	Node->WorldContextObject = WorldContextObject;
	Node->Identifier = Identifier;
	Node->Password = Password;
	return Node;
}

void UMusterBoxAsyncAuthenticate::Activate()
{
	UMusterBoxSubsystem* Subsystem = UMusterBoxFunctionLibrary::GetMusterBox(WorldContextObject.Get());
	if (Subsystem == nullptr)
	{
		FMusterBoxError Error{ 0, TEXT("MusterBox subsystem unavailable") };
		Failure.Broadcast(Error);
		return;
	}
	this->BindErrorCapture(Subsystem);
	Subsystem->OnAuthenticated.AddDynamic(this, &UMusterBoxAsyncAuthenticate::OnAuthDone);
	Subsystem->Authenticate(Identifier, Password);
}

void UMusterBoxAsyncAuthenticate::OnAuthDone(bool bSuccess, const FString& SessionId)
{
	if (bSuccess)
	{
		Success.Broadcast(true, SessionId);
	}
	else
	{
		Failure.Broadcast(ResolveError(PendingError, bCapturedError, TEXT("authentication failed")));
	}
	SetReadyToDestroy();
}

UMusterBoxAsyncRefreshSession* UMusterBoxAsyncRefreshSession::AsyncRefreshSession(
	const UObject* WorldContextObject)
{
	UMusterBoxAsyncRefreshSession* Node = NewObject<UMusterBoxAsyncRefreshSession>();
	Node->WorldContextObject = WorldContextObject;
	return Node;
}

void UMusterBoxAsyncRefreshSession::Activate()
{
	UMusterBoxSubsystem* Subsystem = UMusterBoxFunctionLibrary::GetMusterBox(WorldContextObject.Get());
	if (Subsystem == nullptr)
	{
		FMusterBoxError Error{ 0, TEXT("MusterBox subsystem unavailable") };
		Failure.Broadcast(Error);
		return;
	}
	this->BindErrorCapture(Subsystem);
	Subsystem->OnSessionRefreshed.AddDynamic(this, &UMusterBoxAsyncRefreshSession::OnRefreshDone);
	Subsystem->RefreshSession();
}

void UMusterBoxAsyncRefreshSession::OnRefreshDone(bool bRefreshed)
{
	// {"refreshed":false} is a legitimate outcome (nothing to refresh), not an
	// error; the Failure pin is reserved for an SDK-rejected refresh call.
	if (bRefreshed)
	{
		Success.Broadcast(true);
		return;
	}
	if (bCapturedError)
	{
		Failure.Broadcast(PendingError);
	}
	else
	{
		Success.Broadcast(false);
	}
	SetReadyToDestroy();
}

UMusterBoxAsyncPurchase* UMusterBoxAsyncPurchase::AsyncPurchase(
	const UObject* WorldContextObject, EMusterBoxPurchaseRelay Relay, const FString& RequestJson)
{
	UMusterBoxAsyncPurchase* Node = NewObject<UMusterBoxAsyncPurchase>();
	Node->WorldContextObject = WorldContextObject;
	Node->Relay = Relay;
	Node->RequestJson = RequestJson;
	return Node;
}

void UMusterBoxAsyncPurchase::Activate()
{
	UMusterBoxSubsystem* Subsystem = UMusterBoxFunctionLibrary::GetMusterBox(WorldContextObject.Get());
	if (Subsystem == nullptr)
	{
		FMusterBoxError Error{ 0, TEXT("MusterBox subsystem unavailable") };
		Failure.Broadcast(Error);
		return;
	}
	this->BindErrorCapture(Subsystem);
	Subsystem->OnPurchaseResult.AddDynamic(this, &UMusterBoxAsyncPurchase::OnPurchaseDone);
	switch (Relay)
	{
	case EMusterBoxPurchaseRelay::Request: Subsystem->PurchaseRequest(RequestJson); break;
	case EMusterBoxPurchaseRelay::Verify:  Subsystem->PurchaseVerify(RequestJson);  break;
	case EMusterBoxPurchaseRelay::Report:  Subsystem->PurchaseReport(RequestJson);  break;
	}
}

void UMusterBoxAsyncPurchase::OnPurchaseDone(const FMusterBoxPurchaseResult& Result)
{
	if (Result.bOk)
	{
		Success.Broadcast(Result);
	}
	else
	{
		// Result.Error carries the FFI detail (e.g. code 8); prefer it over the
		// captured OnError so the pin always shows the relay's real code.
		if (Result.Error.Code != 0 || !Result.Error.Message.IsEmpty())
		{
			Failure.Broadcast(Result.Error);
		}
		else
		{
			Failure.Broadcast(ResolveError(PendingError, bCapturedError, TEXT("purchase relay failed")));
		}
	}
	SetReadyToDestroy();
}

UMusterBoxAsyncLogout* UMusterBoxAsyncLogout::AsyncLogout(const UObject* WorldContextObject)
{
	UMusterBoxAsyncLogout* Node = NewObject<UMusterBoxAsyncLogout>();
	Node->WorldContextObject = WorldContextObject;
	return Node;
}

void UMusterBoxAsyncLogout::Activate()
{
	UMusterBoxSubsystem* Subsystem = UMusterBoxFunctionLibrary::GetMusterBox(WorldContextObject.Get());
	if (Subsystem == nullptr)
	{
		FMusterBoxError Error{ 0, TEXT("MusterBox subsystem unavailable") };
		Failure.Broadcast(Error);
		return;
	}
	this->BindErrorCapture(Subsystem);
	Subsystem->OnLogoutComplete.AddDynamic(this, &UMusterBoxAsyncLogout::OnLogoutDone);
	Subsystem->Logout();
}

void UMusterBoxAsyncLogout::OnLogoutDone(bool bSuccess)
{
	if (bSuccess)
	{
		Success.Broadcast();
	}
	else
	{
		Failure.Broadcast(ResolveError(PendingError, bCapturedError, TEXT("logout failed")));
	}
	SetReadyToDestroy();
}
