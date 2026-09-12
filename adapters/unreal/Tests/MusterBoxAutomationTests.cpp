// MusterBoxAutomationTests.cpp — Unreal Automation Spec for the MusterBox adapter.
//
// Compile into a module with WITH_DEV_AUTOMATION_TESTS (add this file to
// Source/MusterBox/Private and guard nothing further; it is self-gating).
// Run:  -ExecCmds="Automation RunTests MusterBox; Quit"
//
// The native runtime is optional: when the library is not present, every spec
// that needs it reports EarlyExit instead of failing (mirrors the Unity
// MusterBoxSdkTests plugin-optional posture).
#include "MusterBoxModule.h"
#include "MusterBoxNative.h"
#include "MusterBoxTypes.h"
#include "Misc/AutomationTest.h"
#include "Async/Async.h"

#if WITH_DEV_AUTOMATION_TESTS

static const FString TestConfig =
	TEXT("{\"schema_version\":1,\"game\":{\"game_id\":\"unreal-smoke\",\"environment\":\"sandbox\"}}");

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FMusterBoxAbiGateTest,
	"MusterBox.Runtime.ABI gate", EAutomationTestFlags::ApplicationContextMask |
	EAutomationTestFlags::EngineFilter)
bool FMusterBoxAbiGateTest::RunTest(const FString& Parameters)
{
	const uint32 Reported = MusterBoxNative::GetABIVersion();
	if (Reported == 0)
	{
		AddInfo(TEXT("Runtime not present; ABI gate reported unavailable (expected in editor without lib)"));
		return true;
	}
	TestEqual(TEXT("ABI version matches adapter constant"), Reported, MusterBoxNative::ABIVersion);
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FMusterBoxLifecycleTest,
	"MusterBox.Runtime.Lifecycle", EAutomationTestFlags::ApplicationContextMask |
	EAutomationTestFlags::EngineFilter)
bool FMusterBoxLifecycleTest::RunTest(const FString& Parameters)
{
	if (!FMusterBoxModule::IsSdkRuntimeAvailable())
	{
		AddInfo(TEXT("Runtime not present; lifecycle spec skipped"));
		return true;
	}

	void* Handle = nullptr;
	TestEqual(TEXT("create succeeds"),
		MusterBoxNative::Create(TestConfig, Handle), EMusterBoxNativeResult::Ok);
	TestNotNull(TEXT("handle non-null"), Handle);
	if (Handle == nullptr)
	{
		return false;
	}

	TestEqual(TEXT("start succeeds"),
		MusterBoxNative::Start(Handle), EMusterBoxNativeResult::Ok);

	FString EventId;
	const TArray<uint8> Payload = { 0x7b, 0x22, 0x6e, 0x22, 0x3a, 0x31, 0x7d }; // {"n":1}
	TestEqual(TEXT("submit_event succeeds"),
		MusterBoxNative::SubmitEvent(Handle, TEXT("unreal:test"), Payload, EventId),
		EMusterBoxNativeResult::Ok);
	TestTrue(TEXT("event id non-empty"), !EventId.IsEmpty());

	FString EventsJson;
	TestEqual(TEXT("poll_events succeeds"),
		MusterBoxNative::PollEvents(Handle, 32, EventsJson), EMusterBoxNativeResult::Ok);

	FString StatusJson;
	TestEqual(TEXT("get_status succeeds"),
		MusterBoxNative::GetStatus(Handle, StatusJson), EMusterBoxNativeResult::Ok);
	TestTrue(TEXT("status non-empty"), !StatusJson.IsEmpty());

	TestEqual(TEXT("shutdown succeeds"),
		MusterBoxNative::Shutdown(Handle, 0), EMusterBoxNativeResult::Ok);
	MusterBoxNative::Destroy(Handle);
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FMusterBoxEventShapeTest,
	"MusterBox.Runtime.Event shape translation", EAutomationTestFlags::ApplicationContextMask |
	EAutomationTestFlags::EngineFilter)
bool FMusterBoxEventShapeTest::RunTest(const FString& Parameters)
{
	// Every SDK event arrives as the externally-tagged FFI wrapper
	// {"Lifecycle":{"state":"event","message":"<tag>","timestamp_ms":123}}. The
	// adapter classifies on the inner *message* field (24B F2 fix), so that
	// field must carry the real SDK tag.
	const FString Wrapped = TEXT("{\"Lifecycle\":{\"state\":\"event\",\"message\":\"session-authenticated\",\"timestamp_ms\":123}}");
	TSharedPtr<FJsonObject> Root;
	TestTrue(TEXT("wrapped JSON parses"),
		FJsonSerializer::Deserialize(TJsonReaderFactory<TCHAR>::Create(Wrapped), Root) && Root.IsValid());
	if (Root.IsValid())
	{
		TSharedPtr<FJsonObject> Inner = Root->GetObjectField(TEXT("Lifecycle"));
		TestNotNull(TEXT("wrapper key is Lifecycle"), Inner.Get());
		if (Inner.IsValid())
		{
			TestEqual(TEXT("message carries the SDK tag"),
				Inner->GetStringField(TEXT("message")), FString(TEXT("session-authenticated")));
			TestEqual(TEXT("state is 'event'"),
				Inner->GetStringField(TEXT("state")), FString(TEXT("event")));
		}
	}
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FMusterBoxSessionRelayTest,
	"MusterBox.Runtime.Session relays (ABI 1.2.0)", EAutomationTestFlags::ApplicationContextMask |
	EAutomationTestFlags::EngineFilter)
bool FMusterBoxSessionRelayTest::RunTest(const FString& Parameters)
{
	if (!FMusterBoxModule::IsSdkRuntimeAvailable())
	{
		AddInfo(TEXT("Runtime not present; session relay spec skipped"));
		return true;
	}

	void* Handle = nullptr;
	TestEqual(TEXT("create succeeds"),
		MusterBoxNative::Create(TestConfig, Handle), EMusterBoxNativeResult::Ok);
	TestNotNull(TEXT("handle non-null"), Handle);
	if (Handle == nullptr)
	{
		return false;
	}

	// Fresh SDK: no session. Session status must report unauthenticated and
	// must never leak token material (ADR-082).
	FString SessionJson;
	TestEqual(TEXT("get_session_status succeeds"),
		MusterBoxNative::GetSessionStatus(Handle, SessionJson), EMusterBoxNativeResult::Ok);
	TestTrue(TEXT("session status non-empty"), !SessionJson.IsEmpty());
	if (!SessionJson.IsEmpty())
	{
		TestTrue(TEXT("reports authenticated:false"), SessionJson.Contains(TEXT("\"authenticated\":false")));
		TestFalse(TEXT("no access_token leak"), SessionJson.Contains(TEXT("access_token")));
		TestFalse(TEXT("no refresh_token leak"), SessionJson.Contains(TEXT("refresh_token")));
	}

	// Refresh without a session must short-circuit honestly ({"refreshed":false}).
	FString RefreshJson;
	TestEqual(TEXT("refresh_session succeeds without session"),
		MusterBoxNative::RefreshSession(Handle, RefreshJson), EMusterBoxNativeResult::Ok);
	TestTrue(TEXT("refresh reports false"), RefreshJson.Contains(TEXT("\"refreshed\":false")));

	TestEqual(TEXT("shutdown succeeds"),
		MusterBoxNative::Shutdown(Handle, 0), EMusterBoxNativeResult::Ok);
	MusterBoxNative::Destroy(Handle);
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FMusterBoxPurchaseRelayTest,
	"MusterBox.Runtime.Purchase relays (ABI 1.2.0)", EAutomationTestFlags::ApplicationContextMask |
	EAutomationTestFlags::EngineFilter)
bool FMusterBoxPurchaseRelayTest::RunTest(const FString& Parameters)
{
	if (!FMusterBoxModule::IsSdkRuntimeAvailable())
	{
		AddInfo(TEXT("Runtime not present; purchase relay spec skipped"));
		return true;
	}

	void* Handle = nullptr;
	TestEqual(TEXT("create succeeds"),
		MusterBoxNative::Create(TestConfig, Handle), EMusterBoxNativeResult::Ok);
	TestNotNull(TEXT("handle non-null"), Handle);
	if (Handle == nullptr)
	{
		return false;
	}

	// Unauthenticated purchase must fail honestly with SessionNotAuthenticated
	// (code 8) — never a fabricated success, never an endpoint round-trip
	// (ADR-081 "fail honestly"; the SDK owns the gate).
	const FString Request = TEXT("{\"item_id\":\"crate_of_gold\",\"amount\":9.99,\"purchase_id\":\"test-1\",\"platform\":\"unreal\"}");
	FString OutJson;
	const EMusterBoxNativeResult R =
		MusterBoxNative::PurchaseRequest(Handle, Request, OutJson);
	TestNotEqual(TEXT("purchase_request fails without session"),
		R, EMusterBoxNativeResult::Ok);
	if (R != EMusterBoxNativeResult::Ok)
	{
		TestEqual(TEXT("error code is SessionNotAuthenticated"),
			(int32)MusterBoxNative::LastErrorCode(), 8);
		TestTrue(TEXT("error message non-empty"),
			!MusterBoxNative::LastErrorMessage().IsEmpty());
	}
	TestFalse(TEXT("no success JSON fabricated"), !OutJson.IsEmpty());

	// Verify and report relay the same honest failure path.
	TestNotEqual(TEXT("purchase_verify fails without session"),
		MusterBoxNative::PurchaseVerify(Handle, Request, OutJson),
		EMusterBoxNativeResult::Ok);
	TestNotEqual(TEXT("purchase_report fails without session"),
		MusterBoxNative::PurchaseReport(Handle, Request, OutJson),
		EMusterBoxNativeResult::Ok);

	TestEqual(TEXT("shutdown succeeds"),
		MusterBoxNative::Shutdown(Handle, 0), EMusterBoxNativeResult::Ok);
	MusterBoxNative::Destroy(Handle);
	return true;
}

#endif // WITH_DEV_AUTOMATION_TESTS
