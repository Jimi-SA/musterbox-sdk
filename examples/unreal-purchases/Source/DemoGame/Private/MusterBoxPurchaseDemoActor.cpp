// MusterBoxPurchaseDemoActor.cpp — secure-purchase sample.
// Runs the three async purchase relays in sequence: PurchaseRequest (mint a
// one-time PIN session, after the SDK's environment pre-flight) -> Verify ->
// Report. Each is a JSON-in / JSON-out relay; the SDK owns all purchase logic
// (ADR-080/083). Without a session the SDK fails honestly with code 8
// (SessionNotAuthenticated) — success is never fabricated.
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
	RunPurchaseFlow();
}

void AMusterBoxPurchaseDemoActor::RunPurchaseFlow()
{
	UMusterBoxSubsystem* MusterBox = UMusterBoxFunctionLibrary::GetMusterBox(this);
	if (MusterBox == nullptr)
	{
		UE_LOG(LogTemp, Error, TEXT("MusterBox purchase demo: subsystem unavailable"));
		return;
	}

	MusterBox->OnPurchaseResult.AddDynamic(this, &AMusterBoxPurchaseDemoActor::OnPurchaseResult);
	MusterBox->OnError.AddDynamic(this, &AMusterBoxPurchaseDemoActor::OnError);

	const FString Config = TEXT("{\"schema_version\":1,\"game\":{\"game_id\":\"unreal-purchases\",\"environment\":\"sandbox\"}}");
	if (!MusterBox->Initialize(Config) || !MusterBox->Start())
	{
		UE_LOG(LogTemp, Error, TEXT("MusterBox purchase demo: initialize/start failed"));
		return;
	}

	PurchaseRequest();
}

void AMusterBoxPurchaseDemoActor::PurchaseRequest()
{
	UMusterBoxSubsystem* MusterBox = UMusterBoxFunctionLibrary::GetMusterBox(this);
	if (MusterBox == nullptr)
	{
		return;
	}

	// Request JSON is passed through verbatim; the SDK owns the schema.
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

void AMusterBoxPurchaseDemoActor::PurchaseVerify()
{
	UMusterBoxSubsystem* MusterBox = UMusterBoxFunctionLibrary::GetMusterBox(this);
	if (MusterBox == nullptr)
	{
		return;
	}

	// A real flow verifies a PIN against the one-time session minted by the
	// Ready outcome. Kept minimal; the SDK owns the PIN session (ADR-080).
	const FString VerifyJson = TEXT("{\"session_id\":\"<from-ready>\",\"pin\":\"0000\"}");
	UE_LOG(LogTemp, Log, TEXT("MusterBox purchase demo: PurchaseVerify %s"), *VerifyJson);
	MusterBox->PurchaseVerify(VerifyJson);
}

void AMusterBoxPurchaseDemoActor::PurchaseReport()
{
	UMusterBoxSubsystem* MusterBox = UMusterBoxFunctionLibrary::GetMusterBox(this);
	if (MusterBox == nullptr)
	{
		return;
	}

	const FString ReportJson = TEXT("{\"purchase_id\":\"demo-purchase-1\",\"status\":\"completed\"}");
	UE_LOG(LogTemp, Log, TEXT("MusterBox purchase demo: PurchaseReport %s"), *ReportJson);
	MusterBox->PurchaseReport(ReportJson);
}

void AMusterBoxPurchaseDemoActor::OnPurchaseResult(const FMusterBoxPurchaseResult& Result)
{
	if (!Result.bOk)
	{
		// Honest relay failure (e.g. code 8 without a session). The SDK never
		// fabricates success; neither does the adapter.
		UE_LOG(LogTemp, Warning,
			TEXT("MusterBox purchase demo: relay failed (code=%u: %s)"),
			Result.Error.Code, *Result.Error.Message);
		return;
	}

	UE_LOG(LogTemp, Log, TEXT("MusterBox purchase demo: relay OK -> %s"), *Result.Json);
	// Interpret Result.Json through the SDK contract: Ready/Blocked for
	// request, Valid/WrongPin/Failed for verify, {"reported":true} for report.
	PurchaseVerify();
}

void AMusterBoxPurchaseDemoActor::OnError(const FMusterBoxError& Error)
{
	UE_LOG(LogTemp, Warning, TEXT("MusterBox purchase demo: error (code=%u: %s)"),
		Error.Code, *Error.Message);
}
