// MusterBoxPurchaseDemoActor.h — secure-purchase sample.
// Demonstrates the three async purchase relays (Request/Verify/Report). The
// SDK owns pre-flight, the PIN session, and the endpoint contract (ADR-080);
// the actor only relays JSON and forwards the outcome.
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
	float Amount = 9.99f;

protected:
	virtual void BeginPlay() override;

private:
	UFUNCTION()
	void OnPurchaseResult(const FMusterBoxPurchaseResult& Result);

	UFUNCTION()
	void OnError(const FMusterBoxError& Error);

	void RunPurchaseFlow();
	void PurchaseRequest();
	void PurchaseVerify();
	void PurchaseReport();
};
