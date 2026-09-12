// MusterBoxDemoActor.h — basic lifecycle demonstration.
// Initialize -> Start -> Authenticate -> SubmitEvent -> PollEvents -> Logout -> Shutdown.
#pragma once

#include "CoreMinimal.h"
#include "GameFramework/Actor.h"
#include "MusterBoxTypes.h"
#include "MusterBoxDemoActor.generated.h"

UCLASS()
class AMusterBoxDemoActor : public AActor
{
	GENERATED_BODY()

public:
	AMusterBoxDemoActor();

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
	void OnLogoutComplete(bool bSuccess);

	UFUNCTION()
	void OnEvent(const FMusterBoxEvent& Event);

	void RunLifecycle();
};
