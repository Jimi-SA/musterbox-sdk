// MusterBoxNative.cpp — thin C ABI wrapper implementation.
// Marshals FString<->UTF-8, calls the 23 frozen musterbox_ffi symbols, and
// enforces the ABI ownership matrix (caller frees owned buffers exactly once).
#include "MusterBoxNative.h"
#include "MusterBoxModule.h"

#include "Dom/JsonObject.h"
#include "Serialization/JsonWriter.h"
#include "Serialization/JsonSerializer.h"

#include "musterbox_ffi.h"

namespace
{
	// Thread-local so a worker-thread result (e.g. authenticate) carries its own
	// FFI error detail back without a data race.
	thread_local uint32 TL_LastErrorCode = 0;
	thread_local FString TL_LastErrorMessage;

	EMusterBoxNativeResult ToNativeResult(enum MusterBoxFfiResult Result)
	{
		switch (Result)
		{
		case MBX_FFI_OK:               return EMusterBoxNativeResult::Ok;
		case MBX_FFI_ERROR:            return EMusterBoxNativeResult::Error;
		case MBX_FFI_NULL_HANDLE:      return EMusterBoxNativeResult::NullHandle;
		case MBX_FFI_INVALID_ARGUMENT: return EMusterBoxNativeResult::InvalidArgument;
		case MBX_FFI_PANIC_CAUGHT:     return EMusterBoxNativeResult::PanicCaught;
		default:                       return EMusterBoxNativeResult::Error;
		}
	}

	void RecordStatus(const MusterBoxFfiStatus& Status)
	{
		if (Status.error_message != nullptr)
		{
			TL_LastErrorCode = Status.error_code;
			TL_LastErrorMessage = MusterBoxNative::FromUtf8CString(Status.error_message);
			// error_message is a heap string owned by the caller: free it once.
			MusterBoxString FreeMe{ Status.error_message, 0 };
			musterbox_string_free(FreeMe);
		}
	}

	FString BufferToJson(const MusterBoxBuffer& Buffer, bool bFree)
	{
		FString Json;
		if (Buffer.data != nullptr && Buffer.length > 0)
		{
			Json = MusterBoxNative::FromUtf8(Buffer.data, static_cast<SIZE_T>(Buffer.length));
		}
		if (bFree)
		{
			musterbox_buffer_free(Buffer);
		}
		return Json;
	}
} // namespace

namespace MusterBoxNative
{
	uint32 GetABIVersion()
	{
		return musterbox_abi_version();
	}

	FString GetSDKVersion()
	{
		// Static, process-lifetime; never freed.
		return FString(UTF8_TO_TCHAR(musterbox_sdk_version()));
	}

	FString GetProtocolVersion()
	{
		return FString(UTF8_TO_TCHAR(musterbox_protocol_version()));
	}

	EMusterBoxNativeResult CheckEnvironmentIntegrity(FString& OutJson)
	{
		MusterBoxBuffer Out{ nullptr, 0 };
		const MusterBoxFfiStatus Status = musterbox_check_environment_integrity(&Out);
		if (Status.result == MBX_FFI_OK)
		{
			OutJson = BufferToJson(Out, true);
		}
		else
		{
			RecordStatus(Status);
		}
		return ToNativeResult(Status.result);
	}

	EMusterBoxNativeResult Create(const FString& ConfigJson, void*& OutHandle)
	{
		const TArray<uint8> Bytes = ToUtf8(ConfigJson);
		MusterBoxSdkHandle* Handle = nullptr;
		const MusterBoxFfiStatus Status = musterbox_create(
			reinterpret_cast<const char*>(Bytes.GetData()),
			static_cast<SIZE_T>(Bytes.Num()),
			&Handle);
		OutHandle = Handle;
		if (Status.result != MBX_FFI_OK)
		{
			RecordStatus(Status);
		}
		return ToNativeResult(Status.result);
	}

	EMusterBoxNativeResult Start(void* Handle)
	{
		const MusterBoxFfiStatus Status = musterbox_start(static_cast<MusterBoxSdkHandle*>(Handle));
		if (Status.result != MBX_FFI_OK)
		{
			RecordStatus(Status);
		}
		return ToNativeResult(Status.result);
	}

	EMusterBoxNativeResult Shutdown(void* Handle, uint32 ShutdownMode)
	{
		const MusterBoxFfiStatus Status = musterbox_shutdown(
			static_cast<MusterBoxSdkHandle*>(Handle), ShutdownMode);
		if (Status.result != MBX_FFI_OK)
		{
			RecordStatus(Status);
		}
		return ToNativeResult(Status.result);
	}

	void Destroy(void* Handle)
	{
		musterbox_destroy(static_cast<MusterBoxSdkHandle*>(Handle));
	}

	EMusterBoxNativeResult Authenticate(void* Handle, const FString& Identifier,
		const FString& Password, FString& OutSessionId)
	{
		// Type conversion: build the {"identifier","password"} JSON the ABI
		// expects. This is marshaling, not authentication logic (ADR-082).
		TSharedPtr<FJsonObject> Auth = MakeShared<FJsonObject>();
		Auth->SetStringField(TEXT("identifier"), Identifier);
		Auth->SetStringField(TEXT("password"), Password);

		FString AuthJson;
		const TSharedRef<TJsonWriter<TCHAR>> Writer = TJsonWriterFactory<TCHAR>::Create(&AuthJson);
		FJsonSerializer::Serialize(Auth.ToSharedRef(), Writer);
		Writer->Close();

		const TArray<uint8> Bytes = ToUtf8(AuthJson);
		MusterBoxString OutSession{ nullptr, 0 };
		const MusterBoxFfiStatus Status = musterbox_authenticate(
			static_cast<MusterBoxSdkHandle*>(Handle),
			reinterpret_cast<const char*>(Bytes.GetData()),
			static_cast<SIZE_T>(Bytes.Num()),
			&OutSession);

		if (Status.result == MBX_FFI_OK)
		{
			if (OutSession.data != nullptr)
			{
				OutSessionId = FromUtf8(reinterpret_cast<const uint8_t*>(OutSession.data),
					static_cast<SIZE_T>(OutSession.length));
				// Session id is owned by the caller; free exactly once.
				musterbox_string_free(OutSession);
			}
		}
		else
		{
			RecordStatus(Status);
		}
		return ToNativeResult(Status.result);
	}

	EMusterBoxNativeResult Logout(void* Handle)
	{
		const MusterBoxFfiStatus Status = musterbox_logout(static_cast<MusterBoxSdkHandle*>(Handle));
		if (Status.result != MBX_FFI_OK)
		{
			RecordStatus(Status);
		}
		return ToNativeResult(Status.result);
	}

	EMusterBoxNativeResult RefreshSession(void* Handle, FString& OutJson)
	{
		MusterBoxBuffer Out{ nullptr, 0 };
		const MusterBoxFfiStatus Status = musterbox_refresh_session(
			static_cast<MusterBoxSdkHandle*>(Handle), &Out);
		if (Status.result == MBX_FFI_OK)
		{
			OutJson = BufferToJson(Out, true);
		}
		else
		{
			RecordStatus(Status);
		}
		return ToNativeResult(Status.result);
	}

	EMusterBoxNativeResult GetSessionStatus(void* Handle, FString& OutJson)
	{
		MusterBoxBuffer Out{ nullptr, 0 };
		const MusterBoxFfiStatus Status = musterbox_get_session_status(
			static_cast<MusterBoxSdkHandle*>(Handle), &Out);
		if (Status.result == MBX_FFI_OK)
		{
			OutJson = BufferToJson(Out, true);
		}
		else
		{
			RecordStatus(Status);
		}
		return ToNativeResult(Status.result);
	}

	// Marshal a JSON request string into the ABI and hand the result buffer
	// back as FString. Shared by the three purchase relays.
	namespace
	{
		EMusterBoxNativeResult RelayJson(void* Handle, const FString& RequestJson,
			MusterBoxFfiStatus(*Call)(MusterBoxSdkHandle*, const char*, size_t, MusterBoxBuffer*),
			FString& OutJson)
		{
			const TArray<uint8> Bytes = ToUtf8(RequestJson);
			MusterBoxBuffer Out{ nullptr, 0 };
			const MusterBoxFfiStatus Status = Call(
				static_cast<MusterBoxSdkHandle*>(Handle),
				reinterpret_cast<const char*>(Bytes.GetData()),
				static_cast<SIZE_T>(Bytes.Num()),
				&Out);
			if (Status.result == MBX_FFI_OK)
			{
				OutJson = BufferToJson(Out, true);
			}
			else
			{
				RecordStatus(Status);
			}
			return ToNativeResult(Status.result);
		}
	} // namespace

	EMusterBoxNativeResult PurchaseRequest(void* Handle, const FString& RequestJson,
		FString& OutJson)
	{
		return RelayJson(Handle, RequestJson, musterbox_purchase_request, OutJson);
	}

	EMusterBoxNativeResult PurchaseVerify(void* Handle, const FString& VerifyJson,
		FString& OutJson)
	{
		return RelayJson(Handle, VerifyJson, musterbox_purchase_verify, OutJson);
	}

	EMusterBoxNativeResult PurchaseReport(void* Handle, const FString& ReportJson,
		FString& OutJson)
	{
		return RelayJson(Handle, ReportJson, musterbox_purchase_report, OutJson);
	}

	EMusterBoxNativeResult SubmitEvent(void* Handle, const FString& EventType,
		const TArray<uint8>& Payload, FString& OutEventId)
	{
		const TArray<uint8> TypeBytes = ToUtf8(EventType);
		MusterBoxString OutEventIdNative{ nullptr, 0 };
		const MusterBoxFfiStatus Status = musterbox_submit_event(
			static_cast<MusterBoxSdkHandle*>(Handle),
			reinterpret_cast<const char*>(TypeBytes.GetData()),
			static_cast<SIZE_T>(TypeBytes.Num()),
			Payload.GetData(),
			static_cast<SIZE_T>(Payload.Num()),
			&OutEventIdNative);

		if (Status.result == MBX_FFI_OK)
		{
			if (OutEventIdNative.data != nullptr)
			{
				OutEventId = FromUtf8(reinterpret_cast<const uint8_t*>(OutEventIdNative.data),
					static_cast<SIZE_T>(OutEventIdNative.length));
				musterbox_string_free(OutEventIdNative);
			}
		}
		else
		{
			RecordStatus(Status);
		}
		return ToNativeResult(Status.result);
	}

	EMusterBoxNativeResult PollEvent(void* Handle, FString& OutEventJson, bool& bOutHadEvent)
	{
		MusterBoxBuffer Out{ nullptr, 0 };
		const MusterBoxFfiStatus Status = musterbox_poll_event(
			static_cast<MusterBoxSdkHandle*>(Handle), &Out);
		if (Status.result == MBX_FFI_OK)
		{
			bOutHadEvent = (Out.data != nullptr && Out.length > 0);
			OutEventJson = BufferToJson(Out, true);
		}
		else
		{
			RecordStatus(Status);
			bOutHadEvent = false;
		}
		return ToNativeResult(Status.result);
	}

	EMusterBoxNativeResult PollEvents(void* Handle, uint32 MaxEvents, FString& OutEventsJson)
	{
		MusterBoxBuffer Out{ nullptr, 0 };
		const MusterBoxFfiStatus Status = musterbox_poll_events(
			static_cast<MusterBoxSdkHandle*>(Handle), MaxEvents, &Out);
		if (Status.result == MBX_FFI_OK)
		{
			OutEventsJson = BufferToJson(Out, true);
		}
		else
		{
			RecordStatus(Status);
		}
		return ToNativeResult(Status.result);
	}

	EMusterBoxNativeResult Tick(void* Handle, uint32 MaxCommands, uint32 MaxTimers,
		uint32 MaxElapsedMs, FString& OutTickResultJson)
	{
		MusterBoxBuffer Out{ nullptr, 0 };
		const MusterBoxFfiStatus Status = musterbox_tick(
			static_cast<MusterBoxSdkHandle*>(Handle),
			MaxCommands, MaxTimers, MaxElapsedMs, &Out);
		if (Status.result == MBX_FFI_OK)
		{
			OutTickResultJson = BufferToJson(Out, true);
		}
		else
		{
			RecordStatus(Status);
		}
		return ToNativeResult(Status.result);
	}

	EMusterBoxNativeResult GetStatus(void* Handle, FString& OutStatusJson)
	{
		MusterBoxBuffer Out{ nullptr, 0 };
		const MusterBoxFfiStatus Status = musterbox_get_status(
			static_cast<MusterBoxSdkHandle*>(Handle), &Out);
		if (Status.result == MBX_FFI_OK)
		{
			OutStatusJson = BufferToJson(Out, true);
		}
		else
		{
			RecordStatus(Status);
		}
		return ToNativeResult(Status.result);
	}

	EMusterBoxNativeResult GetDiagnostics(void* Handle, FString& OutDiagnosticsJson)
	{
		MusterBoxBuffer Out{ nullptr, 0 };
		const MusterBoxFfiStatus Status = musterbox_get_diagnostics(
			static_cast<MusterBoxSdkHandle*>(Handle), &Out);
		if (Status.result == MBX_FFI_OK)
		{
			OutDiagnosticsJson = BufferToJson(Out, true);
		}
		else
		{
			RecordStatus(Status);
		}
		return ToNativeResult(Status.result);
	}

	TArray<uint8> ToUtf8(const FString& Str)
	{
		const FTCHARToUTF8 Converted(*Str);
		TArray<uint8> Bytes;
		Bytes.SetNum(Converted.Length());
		FMemory::Memcpy(Bytes.GetData(), Converted.Get(), Converted.Length());
		return Bytes;
	}

	FString FromUtf8(const uint8_t* Data, SIZE_T Length)
	{
		if (Data == nullptr || Length == 0)
		{
			return FString();
		}
		FUTF8ToTCHAR Converted(reinterpret_cast<const ANSICHAR*>(Data), Length);
		return FString(Converted.Length(), Converted.Get());
	}

	FString FromUtf8CString(const char* Data)
	{
		if (Data == nullptr)
		{
			return FString();
		}
		FUTF8ToTCHAR Converted(Data);
		return FString(Converted.Length(), Converted.Get());
	}

	uint32 LastErrorCode()
	{
		return TL_LastErrorCode;
	}

	FString LastErrorMessage()
	{
		return TL_LastErrorMessage;
	}
} // namespace MusterBoxNative
