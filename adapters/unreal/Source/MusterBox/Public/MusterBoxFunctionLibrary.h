// MusterBoxFunctionLibrary.h — static Blueprint entry points.
// Convenience accessors only; all state lives in the subsystem.
#pragma once

#include "CoreMinimal.h"
#include "Kismet/BlueprintFunctionLibrary.h"
#include "MusterBoxTypes.h"
#include "MusterBoxFunctionLibrary.generated.h"

UCLASS()
class MUSTERBOX_API UMusterBoxFunctionLibrary : public UBlueprintFunctionLibrary
{
	GENERATED_BODY()

public:
	/** Blueprint-safe accessor for the GameInstance MusterBox subsystem. */
	UFUNCTION(BlueprintPure, Category = "MusterBox", meta = (WorldContext = "WorldContextObject"))
	static UMusterBoxSubsystem* GetMusterBox(const UObject* WorldContextObject);

	/** Runtime present and ABI-gated? */
	UFUNCTION(BlueprintPure, Category = "MusterBox", meta = (WorldContext = "WorldContextObject"))
	static bool IsRuntimeAvailable(const UObject* WorldContextObject);

	/**
	 * Reads a UTF-8 JSON config file into a string for Initialize(). This is
	 * pure I/O convenience: the SDK owns all schema validation (missing
	 * game_id / schema_version fails in musterbox_create, surfaced via OnError).
	 * Returns false with OutError set when the file cannot be read.
	 */
	UFUNCTION(BlueprintCallable, Category = "MusterBox")
	static bool LoadConfigFromFile(const FString& FilePath, FString& OutConfigJson,
		FString& OutError);
};
