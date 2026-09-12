// MusterBoxEventsDemoActor.cpp — events sample.
// Demonstrates event submission and the delegate surface: OnEventReceived is
// the lossless catch-all (every SDK event), while known session/status tags
// additionally raise purpose-built delegates. The SDK owns sequencing,
// batching, and delivery; the adapter only drains the outbox on the game
// thread (ADR-025) and forwards.
#include "MusterBoxEventsDemoActor.h"
#include "MusterBoxSubsystem.h"
#include "MusterBoxFunctionLibrary.h"
#include "Engine/GameInstance.h"
#include "Engine/World.h"

AMusterBoxEventsDemoActor::AMusterBoxEventsDemoActor()
{
	PrimaryActorTick.bCanEverTick = false;
}

void AMusterBoxEventsDemoActor::BeginPlay()
{
	Super::BeginPlay();
	RunEventFlow();
}

void AMusterBoxEventsDemoActor::RunEventFlow()
{
	UMusterBoxSubsystem* MusterBox = UMusterBoxFunctionLibrary::GetMusterBox(this);
	if (MusterBox == nullptr)
	{
		UE_LOG(LogTemp, Error, TEXT("MusterBox events demo: subsystem unavailable"));
		return;
	}

	// OnEventReceived fires for every polled SDK event (lossless).
	MusterBox->OnEventReceived.AddDynamic(this, &AMusterBoxEventsDemoActor::OnEvent);
	MusterBox->OnSessionChanged.AddDynamic(this, &AMusterBoxEventsDemoActor::OnSessionChanged);
	MusterBox->OnStatusUpdated.AddDynamic(this, &AMusterBoxEventsDemoActor::OnStatusUpdated);
	MusterBox->OnError.AddDynamic(this, &AMusterBoxEventsDemoActor::OnError);

	const FString Config = TEXT("{\"schema_version\":1,\"game\":{\"game_id\":\"unreal-events\",\"environment\":\"sandbox\"}}");
	if (!MusterBox->Initialize(Config) || !MusterBox->Start())
	{
		UE_LOG(LogTemp, Error, TEXT("MusterBox events demo: initialize/start failed"));
		return;
	}

	// OnEventReceived is drained by the ticker every frame — no manual polling
	// needed. PollEvents() exists only for explicit manual drains (tools).
	UE_LOG(LogTemp, Log, TEXT("MusterBox events demo: lifecycle events will arrive via OnEventReceived"));
	SubmitSampleEvents(MusterBox);
}

void AMusterBoxEventsDemoActor::SubmitSampleEvents(UMusterBoxSubsystem* MusterBox)
{
	// Arbitrary payload bytes; the SDK owns delivery, retries, batching.
	const TArray<uint8> PayloadA = { 0x7b, 0x22, 0x6e, 0x22, 0x3a, 0x31, 0x7d }; // {"n":1}
	const FString IdA = MusterBox->SubmitEvent(TEXT("level:completed"), PayloadA);
	UE_LOG(LogTemp, Log, TEXT("MusterBox events demo: submitted 'level:completed' -> %s"), *IdA);

	const TArray<uint8> PayloadB = { 0x7b, 0x22, 0x6e, 0x22, 0x3a, 0x32, 0x7d }; // {"n":2}
	const FString IdB = MusterBox->SubmitEvent(TEXT("achievement:unlocked"), PayloadB);
	UE_LOG(LogTemp, Log, TEXT("MusterBox events demo: submitted 'achievement:unlocked' -> %s"), *IdB);
}

void AMusterBoxEventsDemoActor::OnEvent(const FMusterBoxEvent& Event)
{
	// Catch-all: every SDK event arrives here, losslessly (PayloadJson is the
	// raw event JSON). Message holds the SDK tag, EventType the outer serde tag.
	UE_LOG(LogTemp, Log, TEXT("MusterBox events demo event: type=%s message=%s ts=%lld"),
		*Event.EventType, *Event.Message, Event.TimestampMs);
}

void AMusterBoxEventsDemoActor::OnSessionChanged(bool bAuthenticated)
{
	UE_LOG(LogTemp, Log, TEXT("MusterBox events demo: session changed -> %d"),
		bAuthenticated ? 1 : 0);
}

void AMusterBoxEventsDemoActor::OnStatusUpdated(const FMusterBoxStatus& Status)
{
	// Rate-limited status projection (every 600 ticks). Raw JSON available via
	// GetStatusJson(); the adapter does not interpret it.
	UE_LOG(LogTemp, Log, TEXT("MusterBox events demo: status state=%s queue=%d events=%d"),
		*Status.State, Status.QueueDepth, Status.EventQueueDepth);
}

void AMusterBoxEventsDemoActor::OnError(const FMusterBoxError& Error)
{
	UE_LOG(LogTemp, Warning, TEXT("MusterBox events demo: error (code=%u: %s)"),
		Error.Code, *Error.Message);
}
