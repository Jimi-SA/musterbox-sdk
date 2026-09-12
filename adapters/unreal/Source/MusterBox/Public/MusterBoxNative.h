// MusterBoxNative.h — thin C ABI wrapper (Layer 2).
//
// Mirrors Unity's NativeBindings/NativeString: every function here only
// marshals between Unreal types and the frozen musterbox_ffi surface (23
// symbols, ABI 1.2.0). There is no business logic in this file.
#pragma once

#include "CoreMinimal.h"
#include "MusterBoxTypes.h"

namespace MusterBoxNative
{
	// Packed ABI version the adapter was built against: (1 << 16) | (2 << 8) | 0.
	constexpr uint32 ABIVersion = 0x00010200u;

	// ── Version (static, never freed) ────────────────────────────────────────
	uint32 GetABIVersion();
	FString GetSDKVersion();      // e.g. "1.0.0"
	FString GetProtocolVersion(); // e.g. "1.0"

	// ── Environment integrity ────────────────────────────────────────────────
	EMusterBoxNativeResult CheckEnvironmentIntegrity(FString& OutJson);

	// ── Lifecycle ────────────────────────────────────────────────────────────
	EMusterBoxNativeResult Create(const FString& ConfigJson, void*& OutHandle);
	EMusterBoxNativeResult Start(void* Handle);
	EMusterBoxNativeResult Shutdown(void* Handle, uint32 ShutdownMode);
	void Destroy(void* Handle); // No-op on nullptr.

	// ── Session ──────────────────────────────────────────────────────────────
	EMusterBoxNativeResult Authenticate(void* Handle, const FString& Identifier,
		const FString& Password, FString& OutSessionId);

	EMusterBoxNativeResult Logout(void* Handle);

	// ABI 1.2.0 relays. Both write a JSON buffer owned by the caller.
	//   refresh: { "refreshed": bool }
	//   status:  { "authenticated": bool, "has_valid_token": bool,
	//              "game_id": string, "session_id": string }
	EMusterBoxNativeResult RefreshSession(void* Handle, FString& OutJson);
	EMusterBoxNativeResult GetSessionStatus(void* Handle, FString& OutJson);

	// ── Secure purchases (ABI 1.2.0) ─────────────────────────────────────────
	// Thin JSON-in / JSON-out relays for PurchaseClient. The SDK owns the
	// environment pre-flight, endpoint contract, and bearer token; the adapter
	// only marshals (ADR-080/083).
	EMusterBoxNativeResult PurchaseRequest(void* Handle, const FString& RequestJson,
		FString& OutJson);
	EMusterBoxNativeResult PurchaseVerify(void* Handle, const FString& VerifyJson,
		FString& OutJson);
	EMusterBoxNativeResult PurchaseReport(void* Handle, const FString& ReportJson,
		FString& OutJson);

	// ── Event submission ─────────────────────────────────────────────────────
	EMusterBoxNativeResult SubmitEvent(void* Handle, const FString& EventType,
		const TArray<uint8>& Payload, FString& OutEventId);

	// ── Event polling ────────────────────────────────────────────────────────
	// bOutHadEvent is false when the outbox is empty (zero-length buffer).
	EMusterBoxNativeResult PollEvent(void* Handle, FString& OutEventJson, bool& bOutHadEvent);
	EMusterBoxNativeResult PollEvents(void* Handle, uint32 MaxEvents, FString& OutEventsJson);

	// ── Manual advance ───────────────────────────────────────────────────────
	EMusterBoxNativeResult Tick(void* Handle, uint32 MaxCommands, uint32 MaxTimers,
		uint32 MaxElapsedMs, FString& OutTickResultJson);

	// ── Status / diagnostics ─────────────────────────────────────────────────
	EMusterBoxNativeResult GetStatus(void* Handle, FString& OutStatusJson);
	EMusterBoxNativeResult GetDiagnostics(void* Handle, FString& OutDiagnosticsJson);

	// ── UTF-8 marshaling (byte counts, never ANSI/TCHAR) ─────────────────────
	TArray<uint8> ToUtf8(const FString& Str);
	FString FromUtf8(const uint8_t* Data, SIZE_T Length);
	FString FromUtf8CString(const char* Data); // NUL-terminated

	// Result detail accessors (used by the subsystem for FMusterBoxError).
	uint32 LastErrorCode();
	FString LastErrorMessage();
}
