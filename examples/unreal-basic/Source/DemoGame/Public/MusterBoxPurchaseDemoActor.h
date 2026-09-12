// MusterBoxPurchaseDemoActor.h — secure-purchase flow demonstration.
// RefreshSession -> PurchaseRequest -> PurchaseVerify -> PurchaseReport.
// The SDK owns pre-flight, the endpoint contract, and the bearer token; the
// adapter only relays JSON (ADR-080/083).
#pragma once

#include "CoreMinimal.h"
#include "GameFramework/Actor.h"
#include "MusterBoxTypes.h"
#include "MusterBoxPurchaseDemoActor.generated.h"

UCLASS()
class AMusterBoxPurchaseDemoActor : public AActor
{
	GENERATED_BODY()

public:
	AMusterBoxPurchaseDemoActor();

	UPROPERTY(EditAnywhere, Category = "MusterBox|Demo")
	FString ItemId = TEXT("crate_of_gold");

	UPROPERTY(EditAnywhere, Category = "MusterBox|Demo")
	double Amount = 9.99;

protected:
	virtual void BeginPlay() override;

private:
	UFUNCTION()
	void OnSessionRefreshed(bool bRefreshed);

	UFUNCTION()
	void OnPurchaseResult(const FMusterBoxPurchaseResult& Result);

	void StepPurchaseRequest();
	void StepPurchaseVerify();

	int32 Step = 0;
};
