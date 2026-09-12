// MusterBoxPurchaseDemoActor.cpp
#include "MusterBoxPurchaseDemoActor.h"
#include "MusterBoxSubsystem.h"
#include "MusterBoxFunctionLibrary.h"

#include "Dom/JsonObject.h"
#include "Serialization/JsonWriter.h"
#include "Serialization/JsonSerializer.h"

AMusterBoxPurchaseDemoActor::AMusterBoxPurchaseDemoActor()
{
	PrimaryActorTick.bCanEverTick = false;
}

void AMusterBoxPurchaseDemoActor::BeginPlay()
{
	Super::BeginPlay();
	StepPurchaseRequest();
}

void AMusterBoxPurchaseDemoActor::StepPurchaseRequest()
{
	UMusterBoxSubsystem* MusterBox = UMusterBoxFunctionLibrary::GetMusterBox(this);
	if (MusterBox == nullptr)
	{
		UE_LOG(LogTemp, Error, TEXT("MusterBox purchase demo: subsystem unavailable"));
		return;
	}

	MusterBox->OnSessionRefreshed.AddDynamic(this, &AMusterBoxPurchaseDemoActor::OnSessionRefreshed);
	MusterBox->OnPurchaseResult.AddDynamic(this, &AMusterBoxPurchaseDemoActor::OnPurchaseResult);

	// Pre-flight + mint a one-time PIN session. The SDK runs the environment
	// integrity check and blocks compromised devices (Ready/Blocked outcome).
	const FString Config = TEXT("{\"schema_version\":1,\"game\":{\"game_id\":\"unreal-basic\",\"environment\":\"sandbox\"}}");
	if (!MusterBox->Initialize(Config) || !MusterBox->Start())
	{
		UE_LOG(LogTemp, Error, TEXT("MusterBox purchase demo: initialize/start failed"));
		return;
	}

	// Refresh needs a session; without one the SDK short-circuits honestly
	// ({"refreshed":false}) and the purchase relay reports
	// SessionNotAuthenticated — the SDK never fabricates success.
	TSharedPtr<FJsonObject> Request = MakeShared<FJsonObject>();
	Request->SetStringField(TEXT("item_id"), ItemId);
	Request->SetNumberField(TEXT("amount"), Amount);
	Request->SetStringField(TEXT("purchase_id"), TEXT("demo-purchase-1"));
	Request->SetStringField(TEXT("platform"), TEXT("unreal"));

	FString RequestJson;
	const TSharedRef<TJsonWriter<TCHAR>> Writer = TJsonWriterFactory<TCHAR>::Create(&RequestJson);
	FJsonSerializer::Serialize(Request.ToSharedRef(), Writer);
	Writer->Close();

	UE_LOG(LogTemp, Log, TEXT("MusterBox purchase demo: PurchaseRequest %s"), *RequestJson);
	MusterBox->PurchaseRequest(RequestJson);
}

void AMusterBoxPurchaseDemoActor::OnSessionRefreshed(bool bRefreshed)
{
	UE_LOG(LogTemp, Log, TEXT("MusterBox purchase demo: session refreshed=%d"), bRefreshed ? 1 : 0);
}

void AMusterBoxPurchaseDemoActor::OnPurchaseResult(const FMusterBoxPurchaseResult& Result)
{
	if (!Result.bOk)
	{
		UE_LOG(LogTemp, Warning,
			TEXT("MusterBox purchase demo: relay failed (code=%u: %s); expected offline without a session"),
			Result.Error.Code, *Result.Error.Message);
		return;
	}
	UE_LOG(LogTemp, Log, TEXT("MusterBox purchase demo: relay OK -> %s"), *Result.Json);
	StepPurchaseVerify();
}

void AMusterBoxPurchaseDemoActor::StepPurchaseVerify()
{
	// A real flow would mint first (Ready -> session_id/session_token) and then
	// verify a PIN against that one-time session. Kept as a stub here; see
	// docs/unreal/PURCHASES.md for the full flow.
	UE_LOG(LogTemp, Log, TEXT("MusterBox purchase demo: verify/report steps follow the PIN flow in Docs/PURCHASES.md"));
}
