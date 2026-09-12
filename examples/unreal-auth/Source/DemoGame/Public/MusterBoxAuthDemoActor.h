// MusterBoxAuthDemoActor.h — authentication sample.
// Authenticate -> SessionStatus -> RefreshSession -> Logout, driven purely
// through the async delegates; no business logic (SDK owns the session).
#pragma once

#include "CoreMinimal.h"
#include "GameFramework/Actor.h"
#include "MusterBoxTypes.h"
#include "MusterBoxAuthDemoActor.generated.h"

UCLASS()
class AMusterBoxAuthDemoActor : public AActor
{
	GENERATED_BODY()

public:
	AMusterBoxAuthDemoActor();

	UPROPERTY(EditAnywhere, Category = "MusterBox|Demo")
	FString Identifier = TEXT("player@example.com");

	UPROPERTY(EditAnywhere, Category = "MusterBox|Demo", meta = (Password = "true"))
	FString Password = TEXT("change-me");

protected:
	virtual void BeginPlay() override;

private:
	UFUNCTION()
	void OnAuthenticated(bool bSuccess, const FString& SessionId);

	UFUNCTION()
	void OnSessionChanged(bool bAuthenticated);

	UFUNCTION()
	void OnSessionRefreshed(bool bRefreshed);

	UFUNCTION()
	void OnLogoutComplete(bool bSuccess);

	UFUNCTION()
	void OnError(const FMusterBoxError& Error);

	UFUNCTION()
	void OnEvent(const FMusterBoxEvent& Event);

	void RunAuthFlow();
	void ShowSessionStatus(class UMusterBoxSubsystem* MusterBox);
	void FinishDemo(class UMusterBoxSubsystem* MusterBox);
};
