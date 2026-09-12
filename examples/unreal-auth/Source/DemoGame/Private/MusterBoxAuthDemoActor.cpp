// MusterBoxAuthDemoActor.cpp — authentication sample.
// Drives the full session lifecycle through the async delegates and logs each
// outcome. The SDK owns login, session state, token refresh, and server-side
// logout; the actor only binds delegates and calls the relay surface.
#include "MusterBoxAuthDemoActor.h"
#include "MusterBoxSubsystem.h"
#include "MusterBoxFunctionLibrary.h"
#include "Engine/GameInstance.h"
#include "Engine/World.h"

AMusterBoxAuthDemoActor::AMusterBoxAuthDemoActor()
{
	PrimaryActorTick.bCanEverTick = false;
}

void AMusterBoxAuthDemoActor::BeginPlay()
{
	Super::BeginPlay();
	RunAuthFlow();
}

void AMusterBoxAuthDemoActor::RunAuthFlow()
{
	UMusterBoxSubsystem* MusterBox = UMusterBoxFunctionLibrary::GetMusterBox(this);
	if (MusterBox == nullptr)
	{
		UE_LOG(LogTemp, Error, TEXT("MusterBox auth demo: subsystem unavailable"));
		return;
	}

	// Bind before calling — all session calls are asynchronous.
	MusterBox->OnAuthenticated.AddDynamic(this, &AMusterBoxAuthDemoActor::OnAuthenticated);
	MusterBox->OnSessionChanged.AddDynamic(this, &AMusterBoxAuthDemoActor::OnSessionChanged);
	MusterBox->OnSessionRefreshed.AddDynamic(this, &AMusterBoxAuthDemoActor::OnSessionRefreshed);
	MusterBox->OnLogoutComplete.AddDynamic(this, &AMusterBoxAuthDemoActor::OnLogoutComplete);
	MusterBox->OnError.AddDynamic(this, &AMusterBoxAuthDemoActor::OnError);
	MusterBox->OnEventReceived.AddDynamic(this, &AMusterBoxAuthDemoActor::OnEvent);

	const FString Config = TEXT("{\"schema_version\":1,\"game\":{\"game_id\":\"unreal-auth\",\"environment\":\"sandbox\"}}");
	if (!MusterBox->Initialize(Config))
	{
		UE_LOG(LogTemp, Error, TEXT("MusterBox auth demo: initialize failed"));
		return;
	}
	if (!MusterBox->Start())
	{
		UE_LOG(LogTemp, Error, TEXT("MusterBox auth demo: start failed"));
		return;
	}

	UE_LOG(LogTemp, Log, TEXT("MusterBox auth demo: authenticating %s"), *Identifier);
	MusterBox->Authenticate(Identifier, Password);
}

void AMusterBoxAuthDemoActor::OnAuthenticated(bool bSuccess, const FString& SessionId)
{
	UMusterBoxSubsystem* MusterBox = UMusterBoxFunctionLibrary::GetMusterBox(this);
	if (MusterBox == nullptr)
	{
		return;
	}

	if (!bSuccess)
	{
		// Offline demo backend expected: authenticate fails honestly. The
		// session status still reports unauthenticated; nothing is fabricated.
		UE_LOG(LogTemp, Warning, TEXT("MusterBox auth demo: authentication failed (offline backend expected)"));
		ShowSessionStatus(MusterBox);
		FinishDemo(MusterBox);
		return;
	}

	UE_LOG(LogTemp, Log, TEXT("MusterBox auth demo: authenticated (session %s)"), *SessionId);
	ShowSessionStatus(MusterBox);

	// Refresh: the SDK decides whether a refresh is needed.
	UE_LOG(LogTemp, Log, TEXT("MusterBox auth demo: refreshing session"));
	MusterBox->RefreshSession();
}

void AMusterBoxAuthDemoActor::OnSessionRefreshed(bool bRefreshed)
{
	UE_LOG(LogTemp, Log, TEXT("MusterBox auth demo: refresh result = %s"),
		bRefreshed ? TEXT("refreshed") : TEXT("not needed / expired — re-authenticate"));

	UMusterBoxSubsystem* MusterBox = UMusterBoxFunctionLibrary::GetMusterBox(this);
	if (MusterBox == nullptr)
	{
		return;
	}
	ShowSessionStatus(MusterBox);
	FinishDemo(MusterBox);
}

void AMusterBoxAuthDemoActor::OnSessionChanged(bool bAuthenticated)
{
	UE_LOG(LogTemp, Log, TEXT("MusterBox auth demo: session authenticated = %d"),
		bAuthenticated ? 1 : 0);
}

void AMusterBoxAuthDemoActor::OnLogoutComplete(bool bSuccess)
{
	UE_LOG(LogTemp, Log, TEXT("MusterBox auth demo: logout complete (success=%d)"), bSuccess ? 1 : 0);
}

void AMusterBoxAuthDemoActor::OnError(const FMusterBoxError& Error)
{
	// FFI code/message verbatim; the adapter does not classify (ADR-088).
	UE_LOG(LogTemp, Warning, TEXT("MusterBox auth demo: error (code=%u: %s)"),
		Error.Code, *Error.Message);
}

void AMusterBoxAuthDemoActor::OnEvent(const FMusterBoxEvent& Event)
{
	UE_LOG(LogTemp, Log, TEXT("MusterBox auth demo event: %s / %s (%lld ms)"),
		*Event.EventType, *Event.Message, Event.TimestampMs);
}

void AMusterBoxAuthDemoActor::ShowSessionStatus(UMusterBoxSubsystem* MusterBox)
{
	const FMusterBoxSessionStatus Status = MusterBox->GetSessionStatus();
	UE_LOG(LogTemp, Log,
		TEXT("MusterBox auth demo: status authenticated=%d has_valid_token=%d game=%s session=%s"),
		Status.bAuthenticated ? 1 : 0, Status.bHasValidToken ? 1 : 0,
		*Status.GameId, *Status.SessionId);
}

void AMusterBoxAuthDemoActor::FinishDemo(UMusterBoxSubsystem* MusterBox)
{
	UE_LOG(LogTemp, Log, TEXT("MusterBox auth demo: logging out"));
	MusterBox->Logout();
}
