// MusterBoxModule.h — Runtime module entry point.
// Owns the LogMusterBox category and the ABI version gate at load.
#pragma once

#include "CoreMinimal.h"
#include "Modules/ModuleInterface.h"
#include "Modules/ModuleManager.h"

MUSTERBOX_API DECLARE_LOG_CATEGORY_EXTERN(LogMusterBox, Log, All);

class MUSTERBOX_API FMusterBoxModule : public IModuleInterface
{
public:
	static FMusterBoxModule& Get()
	{
		return FModuleManager::LoadModuleChecked<FMusterBoxModule>("MusterBox");
	}

	static bool IsAvailable()
	{
		return FModuleManager::Get().IsModuleLoaded("MusterBox");
	}

	/** ABI gate result. true when the runtime was found and reports ABI 1.2.0. */
	static bool IsSdkRuntimeAvailable();

	//~ IModuleInterface
	virtual void StartupModule() override;
	virtual void ShutdownModule() override;
	//~ End IModuleInterface

private:
	bool bRuntimeGated = false;
};
