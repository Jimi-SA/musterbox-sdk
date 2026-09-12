// MusterBoxFunctionLibrary.cpp
#include "MusterBoxFunctionLibrary.h"
#include "MusterBoxSubsystem.h"
#include "MusterBoxModule.h"
#include "Engine/GameInstance.h"
#include "Engine/World.h"
#include "Misc/FileHelper.h"

UMusterBoxSubsystem* UMusterBoxFunctionLibrary::GetMusterBox(const UObject* WorldContextObject)
{
	const UWorld* World = GEngine->GetWorldFromContextObject(WorldContextObject, EGetWorldErrorMode::LogAndReturnNull);
	if (World == nullptr)
	{
		return nullptr;
	}
	UGameInstance* GameInstance = World->GetGameInstance();
	return GameInstance ? GameInstance->GetSubsystem<UMusterBoxSubsystem>() : nullptr;
}

bool UMusterBoxFunctionLibrary::IsRuntimeAvailable(const UObject* WorldContextObject)
{
	return FMusterBoxModule::IsSdkRuntimeAvailable();
}

bool UMusterBoxFunctionLibrary::LoadConfigFromFile(const FString& FilePath,
	FString& OutConfigJson, FString& OutError)
{
	FFileHelper::LoadFileToString(OutConfigJson, *FilePath, FFileHelper::EHashOptions::None);
	if (OutConfigJson.IsEmpty())
	{
		OutError = FString::Printf(TEXT("could not read config file '%s'"), *FilePath);
		return false;
	}
	return true;
}
