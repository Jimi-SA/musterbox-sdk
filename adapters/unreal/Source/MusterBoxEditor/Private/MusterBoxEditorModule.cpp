// MusterBoxEditorModule.cpp
#include "MusterBoxEditorModule.h"

#include "MusterBoxModule.h"
#include "MusterBoxNative.h"
#include "MusterBoxSubsystem.h"

#include "Editor.h"
#include "Engine/GameInstance.h"
#include "Engine/World.h"
#include "Framework/Application/SlateApplication.h"
#include "Framework/MultiBox/MultiBoxBuilder.h"
#include "LevelEditor.h"
#include "Styling/AppStyle.h"
#include "Widgets/Input/SButton.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/Layout/SScrollBox.h"
#include "Widgets/SBoxPanel.h"
#include "Widgets/Text/STextBlock.h"

#define LOCTEXT_NAMESPACE "MusterBox"

FMusterBoxEditorVersions FMusterBoxEditorModule::GetRuntimeVersions()
{
	FMusterBoxEditorVersions Out;
	Out.bRuntimeAvailable = FMusterBoxModule::IsSdkRuntimeAvailable();
	if (Out.bRuntimeAvailable)
	{
		Out.ABIVersion = MusterBoxNative::GetABIVersion();
		Out.SDKVersion = MusterBoxNative::GetSDKVersion();
		Out.ProtocolVersion = MusterBoxNative::GetProtocolVersion();
	}
	return Out;
}

namespace
{
	// The editor is a read-only diagnostics surface: it displays runtime
	// identity plus (when a live subsystem exists) the current status JSON.
	// Nothing here configures or drives the SDK.
	class SMusterBoxDiagnosticsPanel : public SCompoundWidget
	{
	public:
		SLATE_BEGIN_ARGS(SMusterBoxDiagnosticsPanel) {}
		SLATE_END_ARGS()

		void Construct(const FArguments&)
		{
			Rebuild();
		}

		void Rebuild()
		{
			TArray<FText> Lines;
			const FMusterBoxEditorVersions V = FMusterBoxEditorModule::GetRuntimeVersions();

			if (!V.bRuntimeAvailable)
			{
				Lines.Add(LOCTEXT("RuntimeMissing",
					"Runtime not loaded or ABI-mismatched. Install the native library under "
					"ThirdParty/MusterBoxSDK/lib/<platform>/ and restart the editor."));
			}
			else
			{
				Lines.Add(FText::Format(LOCTEXT("RuntimeOk", "Runtime available: ABI 0x{0}"),
					FText::FromString(FString::Printf(TEXT("%08X"), V.ABIVersion))));
				Lines.Add(FText::Format(LOCTEXT("SdkVersion", "SDK version: {0}"),
					FText::FromString(V.SDKVersion)));
				Lines.Add(FText::Format(LOCTEXT("ProtocolVersion", "Protocol version: {0}"),
					FText::FromString(V.ProtocolVersion)));
			}

			// A subsystem only exists once a GameInstance runs; in the editor
			// this is usually the PIE world. Best-effort status projection.
			if (UWorld* World = GEditor ? GEditor->GetEditorWorldContext().World() : nullptr)
			{
				if (UGameInstance* GI = World->GetGameInstance())
				{
					if (UMusterBoxSubsystem* MB = GI->GetSubsystem<UMusterBoxSubsystem>())
					{
						Lines.Add(FText::Format(LOCTEXT("SubsystemState", "Subsystem initialized: {0}"),
							MB->IsInitialized()
								? FText::FromString(TEXT("yes"))
								: FText::FromString(TEXT("no"))));
						if (MB->IsInitialized())
						{
							Lines.Add(FText::Format(LOCTEXT("SessionAuth", "Session authenticated: {0}"),
								MB->GetSessionStatus().bAuthenticated
									? FText::FromString(TEXT("yes"))
									: FText::FromString(TEXT("no"))));
							Lines.Add(FText::FromString(MB->GetStatusJson()));
						}
					}
				}
			}

			FString Details;
			for (const FText& Line : Lines)
			{
				Details += Line.ToString();
				Details += TEXT("\n");
			}

			ChildSlot
			[
				SNew(SBorder)
				.Padding(12.f)
				[
					SNew(SVerticalBox)
					+ SVerticalBox::Slot()
						.AutoHeight()
						.Padding(0.f, 0.f, 0.f, 8.f)
						[
							SNew(STextBlock)
							.Text(LOCTEXT("PanelTitle", "MusterBox SDK Diagnostics"))
							.TextStyle(FAppStyle::Get(), "DetailsView.CategoryTextStyle")
						]
					+ SVerticalBox::Slot()
						.FillHeight(1.f)
						[
							SNew(SScrollBox)
							+ SScrollBox::Slot()
							[
								SNew(STextBlock)
								.Text(FText::FromString(Details))
							]
						]
					+ SVerticalBox::Slot()
						.AutoHeight()
						.HAlign(HAlign_Right)
						.Padding(0.f, 8.f, 0.f, 0.f)
						[
							SNew(SButton)
							.Text(LOCTEXT("Refresh", "Refresh"))
							.OnClicked_Lambda([this]() { Rebuild(); return FReply::Handled(); })
						]
				]
			];
		}
	};
} // namespace

void FMusterBoxEditorModule::StartupModule()
{
	if (FMusterBoxModule::IsSdkRuntimeAvailable())
	{
		UE_LOG(LogMusterBox, Log, TEXT("MusterBox runtime available (SDK %s, protocol %s)"),
			*MusterBoxNative::GetSDKVersion(), *MusterBoxNative::GetProtocolVersion());
	}
	else
	{
		UE_LOG(LogMusterBox, Warning,
			TEXT("MusterBox runtime not loaded. Install the native library under the plugin's "
				"ThirdParty/MusterBoxSDK/lib/<platform>/ directory before running a MusterBox game."));
	}

	// Register a Tools > MusterBox > Open Diagnostics entry so the version/ABI
	// viewer is reachable from the editor UI.
	FLevelEditorModule& LevelEditor =
		FModuleManager::LoadModuleChecked<FLevelEditorModule>("LevelEditor");
	LevelEditor.GetMenuExtensibilityManager()->AddMenuBarExtension(
		"Tools", EExtensionHook::After, nullptr,
		FMenuBarExtensionDelegate::CreateRaw(this, &FMusterBoxEditorModule::AddToolsMenuEntry));
}

void FMusterBoxEditorModule::ShutdownModule()
{
	CloseDiagnosticsWindow();
}

void FMusterBoxEditorModule::AddToolsMenuEntry(FMenuBarBuilder& MenuBarBuilder)
{
	MenuBarBuilder.AddPullDownMenu(
		LOCTEXT("MusterBoxMenu", "MusterBox"),
		LOCTEXT("MusterBoxMenuTooltip", "MusterBox SDK diagnostics"),
		FNewMenuDelegate::CreateRaw(this, &FMusterBoxEditorModule::FillMusterBoxMenu),
		"MusterBox");
}

void FMusterBoxEditorModule::FillMusterBoxMenu(FMenuBuilder& MenuBuilder)
{
	MenuBuilder.AddMenuEntry(
		LOCTEXT("OpenDiagnostics", "Open Diagnostics"),
		LOCTEXT("OpenDiagnosticsTooltip", "Show SDK version / ABI / status"),
		FSlateIcon(),
		FUIAction(FExecuteAction::CreateRaw(this, &FMusterBoxEditorModule::OpenDiagnosticsWindow)));
}

void FMusterBoxEditorModule::OpenDiagnosticsWindow()
{
	if (DiagnosticsWindow.IsValid())
	{
		DiagnosticsWindow->BringToFront();
		return;
	}

	DiagnosticsWindow = SNew(SWindow)
		.Title(LOCTEXT("WindowTitle", "MusterBox SDK Diagnostics"))
		.ClientSize(FVector2D(560, 360))
		.SupportsMaximize(false)
		.SupportsMinimize(false)
		[
			SNew(SMusterBoxDiagnosticsPanel)
		];

	FSlateApplication::Get().AddWindow(DiagnosticsWindow.ToSharedRef());
}

void FMusterBoxEditorModule::CloseDiagnosticsWindow()
{
	if (DiagnosticsWindow.IsValid())
	{
		DiagnosticsWindow->RequestDestroyWindow();
		DiagnosticsWindow.Reset();
	}
}

#undef LOCTEXT_NAMESPACE

IMPLEMENT_MODULE(FMusterBoxEditorModule, MusterBoxEditor)
