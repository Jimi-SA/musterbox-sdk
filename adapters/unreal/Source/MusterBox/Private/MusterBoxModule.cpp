// MusterBoxModule.cpp
#include "MusterBoxModule.h"
#include "MusterBoxNative.h"

DEFINE_LOG_CATEGORY(LogMusterBox);

#define LOCTEXT_NAMESPACE "MusterBox"

void FMusterBoxModule::StartupModule()
{
	// ABI gate (ADR-051/088): the adapter refuses to run against any other ABI.
	const uint32 Reported = MusterBoxNative::GetABIVersion();
	const uint32 Expected = MusterBoxNative::ABIVersion;
	if (Reported == 0)
	{
		UE_LOG(LogMusterBox, Error, TEXT("MusterBox runtime not loaded (musterbox_abi_version()==0). "
			"Install the native library via the MusterBox plugin ThirdParty/MusterBoxSDK/lib/<platform>/."));
		bRuntimeGated = false;
		return;
	}
	if (Reported != Expected)
	{
		UE_LOG(LogMusterBox, Error, TEXT("MusterBox ABI mismatch: adapter expects %08x, runtime reports %08x. "
			"Refusing to initialize."), Expected, Reported);
		bRuntimeGated = false;
		return;
	}
	bRuntimeGated = true;
	UE_LOG(LogMusterBox, Log, TEXT("MusterBox runtime OK (ABI %08x, SDK %s, protocol %s)"),
		Reported, *MusterBoxNative::GetSDKVersion(), *MusterBoxNative::GetProtocolVersion());
}

void FMusterBoxModule::ShutdownModule()
{
	bRuntimeGated = false;
}

bool FMusterBoxModule::IsSdkRuntimeAvailable()
{
	const FMusterBoxModule* Module = FModuleManager::GetModulePtr<FMusterBoxModule>("MusterBox");
	return Module != nullptr && Module->bRuntimeGated;
}

#undef LOCTEXT_NAMESPACE

IMPLEMENT_MODULE(FMusterBoxModule, MusterBox)
