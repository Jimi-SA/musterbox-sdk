// MusterBoxEditorModule.h — Editor-only module (validation, version/ABI viewer).
#pragma once

#include "CoreMinimal.h"
#include "Modules/ModuleInterface.h"
#include "Modules/ModuleManager.h"
#include "Widgets/SWindow.h"

// Read-only projection of the runtime identity surfaced in the editor.
struct FMusterBoxEditorVersions
{
	bool bRuntimeAvailable = false;
	uint32 ABIVersion = 0;
	FString SDKVersion;
	FString ProtocolVersion;
};

class MUSTERBOXEDITOR_API FMusterBoxEditorModule : public IModuleInterface
{
public:
	static FMusterBoxEditorModule& Get()
	{
		return FModuleManager::LoadModuleChecked<FMusterBoxEditorModule>("MusterBoxEditor");
	}

	static FMusterBoxEditorVersions GetRuntimeVersions();

	// Opens the MusterBox diagnostics window (Slate). Safe to call anytime;
	// reused when already open.
	void OpenDiagnosticsWindow();
	void CloseDiagnosticsWindow();

	virtual void StartupModule() override;
	virtual void ShutdownModule() override;

private:
	void AddToolsMenuEntry(class FMenuBarBuilder& MenuBarBuilder);
	void FillMusterBoxMenu(class FMenuBuilder& MenuBuilder);

	TSharedPtr<SWindow> DiagnosticsWindow;
};
