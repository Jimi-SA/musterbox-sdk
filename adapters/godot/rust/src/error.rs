use gdext::prelude::*;

use musterbox_sdk::SdkError;

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub struct MusterBoxError {
    base: Base<RefCounted>,

    #[var]
    pub code: i32,

    #[var]
    pub code_string: GString,

    #[var]
    pub message: GString,
}

#[godot_api]
impl MusterBoxError {
    pub fn from_sdk_error(error: &SdkError) -> Gd<Self> {
        let mut instance: Gd<Self> = Gd::default();
        {
            let mut guard = instance.bind_mut();
            guard.code = code_for_error(error);
            guard.code_string = GString::from(error.code_str());
            guard.message = message_for_error(error);
        }
        instance
    }
}

fn code_for_error(error: &SdkError) -> i32 {
    match error {
        SdkError::InitializationFailed { .. } => 1,
        SdkError::NotRunning { .. } => 2,
        SdkError::AlreadyRunning { .. } => 3,
        SdkError::InvalidConfig { .. } => 4,
        SdkError::PipelineFull { .. } => 5,
        SdkError::ShutdownTimeout { .. } => 6,
        SdkError::SessionNotAuthenticated { .. } => 8,
        SdkError::EventTooLarge { .. } => 9,
        SdkError::InvalidEventPayload { .. } => 10,
        SdkError::ManualTickRequired { .. } => 11,
        SdkError::Internal { .. } => 13,
        SdkError::SessionError { .. } => 50,
        SdkError::ProtocolError { .. } => 60,
    }
}

fn message_for_error(error: &SdkError) -> GString {
    let message = match error {
        SdkError::InitializationFailed { message, .. } => message.clone(),
        SdkError::NotRunning { .. } => "SDK is not running".to_string(),
        SdkError::AlreadyRunning { .. } => "SDK is already running".to_string(),
        SdkError::InvalidConfig { message, .. } => message.clone(),
        SdkError::PipelineFull { capacity, .. } => {
            format!("Pipeline is full (capacity: {capacity})")
        }
        SdkError::ShutdownTimeout { .. } => "Shutdown timed out".to_string(),
        SdkError::SessionNotAuthenticated { .. } => "Session not authenticated".to_string(),
        SdkError::EventTooLarge { max_bytes, .. } => {
            format!("Event exceeds maximum size of {max_bytes} bytes")
        }
        SdkError::InvalidEventPayload { message, .. } => message.clone(),
        SdkError::ManualTickRequired { .. } => "Manual tick required".to_string(),
        SdkError::Internal { message, .. } => message.clone(),
        SdkError::SessionError { message, .. } => message.clone(),
        SdkError::ProtocolError { message, .. } => message.clone(),
    };
    GString::from(message.as_str())
}
