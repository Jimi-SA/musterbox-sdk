// MusterBoxDemoActor.cpp
#include "MusterBoxDemoActor.h"
#include "MusterBoxSubsystem.h"
#include "MusterBoxFunctionLibrary.h"
#include "Engine/GameInstance.h"
#include "Engine/World.h"

AMusterBoxDemoActor::AMusterBoxDemoActor()
{
	PrimaryActorTick.bCanEverTick = false;
}

void AMusterBoxDemoActor::BeginPlay()
{
	Super::BeginPlay();
	RunLifecycle();
}

void AMusterBoxDemoActor::RunLifecycle()
{
	UMusterBoxSubsystem* MusterBox = UMusterBoxFunctionLibrary::GetMusterBox(this);
	if (MusterBox == nullptr)
	{
		UE_LOG(LogTemp, Error, TEXT("MusterBox demo: subsystem unavailable"));
		return;
	}

	UE_LOG(LogTemp, Log, TEXT("MusterBox demo: SDK %s"), *MusterBox->GetSDKVersion());
	MusterBox->OnAuthenticated.AddDynamic(this, &AMusterBoxDemoActor::OnAuthenticated);
	MusterBox->OnLogoutComplete.AddDynamic(this, &AMusterBoxDemoActor::OnLogoutComplete);
	MusterBox->OnEventReceived.AddDynamic(this, &AMusterBoxDemoActor::OnEvent);

	const FString Config = TEXT("{\"schema_version\":1,\"game\":{\"game_id\":\"unreal-basic\",\"environment\":\"sandbox\"}}");
	if (!MusterBox->Initialize(Config))
	{
		UE_LOG(LogTemp, Error, TEXT("MusterBox demo: initialize failed"));
		return;
	}
	if (!MusterBox->Start())
	{
		UE_LOG(LogTemp, Error, TEXT("MusterBox demo: start failed"));
		return;
	}

	UE_LOG(LogTemp, Log, TEXT("MusterBox demo: submitting event"));
	const FString EventId = MusterBox->SubmitEvent(TEXT("unreal:demo"),
		TArray<uint8>({ 0x7b, 0x22, 0x64, 0x65, 0x6d, 0x6f, 0x22, 0x3a, 0x31, 0x7d })); // {"demo":1}
	UE_LOG(LogTemp, Log, TEXT("MusterBox demo: event id %s"), *EventId);

	UE_LOG(LogTemp, Log, TEXT("MusterBox demo: authenticating %s"), *Identifier);
	MusterBox->Authenticate(Identifier, Password);
}

void AMusterBoxDemoActor::OnAuthenticated(bool bSuccess, const FString& SessionId)
{
	UMusterBoxSubsystem* MusterBox = UMusterBoxFunctionLibrary::GetMusterBox(this);
	if (MusterBox == nullptr)
	{
		return;
	}

	if (bSuccess)
	{
		UE_LOG(LogTemp, Log, TEXT("MusterBox demo: authenticated (session %s)"), *SessionId);
		UE_LOG(LogTemp, Log, TEXT("MusterBox demo: draining events"));
		const int32 Count = MusterBox->PollEvents(64);
		UE_LOG(LogTemp, Log, TEXT("MusterBox demo: drained %d events"), Count);
	}
	else
	{
		UE_LOG(LogTemp, Warning, TEXT("MusterBox demo: authentication failed (offline demo backend expected)"));
	}

	// Logout is asynchronous (server-side revocation is a network call): the
	// subsystem signals completion via OnLogoutComplete before the SDK is torn
	// down, and Shutdown() itself waits for in-flight workers.
	MusterBox->Logout();
}

void AMusterBoxDemoActor::OnLogoutComplete(bool bSuccess)
{
	UMusterBoxSubsystem* MusterBox = UMusterBoxFunctionLibrary::GetMusterBox(this);
	if (MusterBox == nullptr)
	{
		return;
	}
	UE_LOG(LogTemp, Log, TEXT("MusterBox demo: logout complete (success=%d); shutting down"),
		bSuccess ? 1 : 0);
	MusterBox->Shutdown(EMusterBoxShutdownMode::Graceful);
	UE_LOG(LogTemp, Log, TEXT("MusterBox demo: shutdown complete"));
}

void AMusterBoxDemoActor::OnEvent(const FMusterBoxEvent& Event)
{
	UE_LOG(LogTemp, Log, TEXT("MusterBox demo event: %s / %s (%lld ms)"),
		*Event.EventType, *Event.Message, Event.TimestampMs);
}
