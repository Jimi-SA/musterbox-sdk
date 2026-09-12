// MusterBoxEventsDemoActor.h — events sample.
// Submits events and reacts to every SDK event through the delegate surface.
#pragma once

#include "CoreMinimal.h"
#include "GameFramework/Actor.h"
#include "MusterBoxTypes.h"
#include "MusterBoxEventsDemoActor.generated.h"

UCLASS()
class AMusterBoxEventsDemoActor : public AActor
{
	GENERATED_BODY()

public:
	AMusterBoxEventsDemoActor();

protected:
	virtual void BeginPlay() override;

private:
	UFUNCTION()
	void OnEvent(const FMusterBoxEvent& Event);

	UFUNCTION()
	void OnSessionChanged(bool bAuthenticated);

	UFUNCTION()
	void OnStatusUpdated(const FMusterBoxStatus& Status);

	UFUNCTION()
	void OnError(const FMusterBoxError& Error);

	void RunEventFlow();
	void SubmitSampleEvents(class UMusterBoxSubsystem* MusterBox);
};
