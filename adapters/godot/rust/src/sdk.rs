use std::collections::HashMap;
use std::sync::Mutex;

use gdext::prelude::*;

use musterbox_sdk::{
    MusterBoxSdk, PlayerContext, SdkError, SdkEvent, SdkLifecycleState, ShutdownMode, TickBudget,
    WalletStreamState,
};

use crate::config::MusterBoxConfigResource;

fn err_code_and_msg(error: &SdkError) -> (i32, GString) {
    let code = match error {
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
    };
    (code, GString::from(&error.to_string()))
}

fn sdk_event_to_dict(event: &SdkEvent) -> VarDictionary {
    let mut dict = VarDictionary::new();
    match event {
        SdkEvent::Lifecycle(ev) => {
            let payload = serde_json::json!({
                "state": ev.state,
                "message": ev.message,
            });
            let payload_bytes = serde_json::to_vec(&payload).unwrap_or_default();
            let mut pba = PackedByteArray::new();
            for &b in &payload_bytes {
                pba.push(b);
            }
            dict.set("type", &GString::from("lifecycle"));
            dict.set("payload", &pba);
            dict.set("timestamp_ms", ev.timestamp_ms as i64);
        }
        SdkEvent::Session(ev) => {
            let payload = serde_json::json!({
                "kind": ev.kind,
                "message": ev.message,
            });
            let payload_bytes = serde_json::to_vec(&payload).unwrap_or_default();
            let mut pba = PackedByteArray::new();
            for &b in &payload_bytes {
                pba.push(b);
            }
            dict.set("type", &GString::from("session"));
            dict.set("payload", &pba);
            dict.set("timestamp_ms", ev.timestamp_ms as i64);
        }
        SdkEvent::Pipeline(ev) => {
            let payload = serde_json::json!({
                "kind": ev.kind,
                "events_processed": ev.events_processed,
                "errors": ev.errors,
            });
            let payload_bytes = serde_json::to_vec(&payload).unwrap_or_default();
            let mut pba = PackedByteArray::new();
            for &b in &payload_bytes {
                pba.push(b);
            }
            dict.set("type", &GString::from("pipeline"));
            dict.set("payload", &pba);
            dict.set("timestamp_ms", ev.timestamp_ms as i64);
        }
        SdkEvent::Protocol(value) => {
            let payload_bytes = serde_json::to_vec(value).unwrap_or_default();
            let mut pba = PackedByteArray::new();
            for &b in &payload_bytes {
                pba.push(b);
            }
            dict.set("type", &GString::from("protocol"));
            dict.set("payload", &pba);
            dict.set("timestamp_ms", 0i64);
        }
    }
    dict
}

fn lifecycle_state_to_string(state: &SdkLifecycleState) -> GString {
    match state {
        SdkLifecycleState::Uninitialized => GString::from("uninitialized"),
        SdkLifecycleState::Starting => GString::from("starting"),
        SdkLifecycleState::Running => GString::from("running"),
        SdkLifecycleState::Degraded => GString::from("degraded"),
        SdkLifecycleState::Stopping => GString::from("stopping"),
        SdkLifecycleState::Stopped => GString::from("stopped"),
        SdkLifecycleState::Failed => GString::from("failed"),
    }
}

#[derive(GodotClass)]
#[class(base=Node)]
pub struct MusterBoxNode {
    base: Base<Node>,
    sdk: Mutex<Option<MusterBoxSdk>>,
    config_resource: Option<Gd<MusterBoxConfigResource>>,
}

#[godot_api]
impl MusterBoxNode {
    #[func]
    pub fn set_config(&mut self, config: Gd<MusterBoxConfigResource>) {
        self.config_resource = Some(config);
    }

    #[func]
    pub fn initialize(&mut self) -> i32 {
        let config_result = match self.config_resource.as_ref() {
            Some(cr) => cr.bind().try_validate(),
            None => Err(GString::from("MusterBoxConfigResource not assigned")),
        };

        let outcome: Result<(), (i32, GString)> = match config_result {
            Err(msg) => Err((4, msg)),
            Ok(validated) => {
                let mut guard = self.sdk.lock().unwrap();
                if guard.is_some() {
                    return 0;
                }
                match MusterBoxSdk::initialize(validated) {
                    Ok(sdk) => {
                        *guard = Some(sdk);
                        Ok(())
                    }
                    Err(e) => Err(err_code_and_msg(&e)),
                }
            }
        };

        match outcome {
            Ok(()) => {
                self.signals().sdk_initialized().emit();
                0
            }
            Err((code, msg)) => {
                self.signals().sdk_error().emit(code, &msg.clone());
                code
            }
        }
    }

    #[func]
    pub fn start(&mut self) -> i32 {
        let outcome: Result<(), (i32, GString)> = {
            let guard = self.sdk.lock().unwrap();

            match guard.as_ref() {
                Some(sdk) => sdk.start().map_err(|e| err_code_and_msg(&e)),
                None => Err((1, GString::from("SDK not initialized"))),
            }
        };

        match outcome {
            Ok(()) => {
                self.signals().sdk_started().emit();
                0
            }
            Err((code, msg)) => {
                self.signals().sdk_error().emit(code, &msg.clone());
                code
            }
        }
    }

    #[func]
    pub fn shutdown(&mut self, mode: i32) -> i32 {
        let shutdown_mode = if mode == 0 {
            ShutdownMode::Graceful
        } else {
            ShutdownMode::Immediate
        };

        let outcome: Result<(), (i32, GString)> = {
            let guard = self.sdk.lock().unwrap();

            match guard.as_ref() {
                Some(sdk) => sdk
                    .shutdown(shutdown_mode)
                    .map_err(|e| err_code_and_msg(&e)),
                None => Err((1, GString::from("SDK not initialized"))),
            }
        };

        match outcome {
            Ok(()) => {
                self.signals().sdk_stopped().emit();
                0
            }
            Err((code, msg)) => {
                self.signals().sdk_error().emit(code, &msg.clone());
                code
            }
        }
    }

    #[func]
    pub fn submit_event(&mut self, event_type: GString, payload: PackedByteArray) -> GString {
        let outcome: Result<GString, (i32, GString)> = {
            let guard = self.sdk.lock().unwrap();

            let event_type_str = event_type.to_string();
            let payload_bytes: Vec<u8> = payload.as_slice().to_vec();

            match guard.as_ref() {
                Some(sdk) => match sdk.submit_event(&event_type_str, &payload_bytes) {
                    Ok(event_id) => Ok(GString::from(&event_id.to_string())),
                    Err(e) => Err(err_code_and_msg(&e)),
                },
                None => Err((1, GString::from("SDK not initialized"))),
            }
        };

        match outcome {
            Ok(event_id) => event_id,
            Err((code, msg)) => {
                self.signals().sdk_error().emit(code, &msg.clone());
                GString::new()
            }
        }
    }

    #[func]
    pub fn poll_events(&mut self, max_count: i32) -> Array<VarDictionary> {
        let mut result = Array::<VarDictionary>::new();

        let events: Vec<SdkEvent> = {
            let guard = self.sdk.lock().unwrap();

            match guard.as_ref() {
                Some(sdk) => {
                    let count = if max_count > 0 { max_count as usize } else { 0 };
                    sdk.poll_events(count)
                }
                None => return result,
            }
        };

        for event in &events {
            let dict = sdk_event_to_dict(event);
            let event_type: GString = dict
                .get("type")
                .and_then(|v| v.try_to::<GString>().ok())
                .unwrap_or_default();
            let payload: PackedByteArray = dict
                .get("payload")
                .and_then(|v| v.try_to::<PackedByteArray>().ok())
                .unwrap_or_default();
            let ts: i64 = dict
                .get("timestamp_ms")
                .and_then(|v| v.try_to::<i64>().ok())
                .unwrap_or_default();
            self.signals()
                .event_received()
                .emit(&event_type, &payload, ts);
            result.push(&dict);
        }

        result
    }

    #[func]
    pub fn authenticate(&mut self, game_id: GString, player_context: VarDictionary) -> i32 {
        let outcome: Result<(), (i32, GString)> = {
            let guard = self.sdk.lock().unwrap();

            let player_id = player_context
                .get("player_id")
                .and_then(|v| v.try_to::<GString>().ok())
                .map(|s| s.to_string());

            let display_name = player_context
                .get("display_name")
                .and_then(|v| v.try_to::<GString>().ok())
                .map(|s| s.to_string());

            let mut metadata = HashMap::new();
            if let Some(meta_dict) = player_context
                .get("metadata")
                .and_then(|v| v.try_to::<VarDictionary>().ok())
            {
                for (key_var, value_var) in meta_dict.iter_shared() {
                    if let Ok(k) = key_var.try_to::<GString>() {
                        if let Ok(v) = value_var.try_to::<GString>() {
                            metadata.insert(k.to_string(), v.to_string());
                        }
                    }
                }
            }

            let context = PlayerContext {
                player_id,
                display_name,
                metadata,
            };

            match guard.as_ref() {
                Some(sdk) => match sdk.authenticate(&game_id.to_string(), context) {
                    Ok(()) => Ok(()),
                    Err(e) => Err(err_code_and_msg(&e)),
                },
                None => Err((1, GString::from("SDK not initialized"))),
            }
        };

        match outcome {
            Ok(()) => {
                self.signals().session_changed().emit(true);
                0
            }
            Err((code, msg)) => {
                self.signals().sdk_error().emit(code, &msg.clone());
                code
            }
        }
    }

    #[func]
    pub fn logout(&mut self) -> i32 {
        let outcome: Result<(), (i32, GString)> = {
            let guard = self.sdk.lock().unwrap();

            match guard.as_ref() {
                Some(sdk) => sdk.logout().map_err(|e| err_code_and_msg(&e)),
                None => Err((1, GString::from("SDK not initialized"))),
            }
        };

        match outcome {
            Ok(()) => {
                self.signals().session_changed().emit(false);
                0
            }
            Err((code, msg)) => {
                self.signals().sdk_error().emit(code, &msg.clone());
                code
            }
        }
    }

    #[func]
    pub fn get_status(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();

        let guard = self.sdk.lock().unwrap();

        match guard.as_ref() {
            Some(sdk) => {
                let status = sdk.status();
                dict.set(
                    "lifecycle_state",
                    &lifecycle_state_to_string(&status.lifecycle),
                );
                dict.set("session_authenticated", status.session_authenticated);
                dict.set("queue_depth", status.queue_depth as i32);
                dict.set("event_queue_depth", status.event_queue_depth as i32);
                dict.set("uptime_ms", status.uptime_ms.map(|v| v as i64).unwrap_or(0));
                dict.set("pipeline_status", &GString::from(&status.pipeline_status));
            }
            None => {
                dict.set("lifecycle_state", &GString::from("uninitialized"));
                dict.set("session_authenticated", false);
                dict.set("queue_depth", 0i32);
                dict.set("event_queue_depth", 0i32);
                dict.set("uptime_ms", 0i64);
                dict.set("pipeline_status", &GString::from("inactive"));
            }
        }

        dict
    }

    #[func]
    pub fn get_session_status(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();

        let guard = self.sdk.lock().unwrap();

        match guard.as_ref() {
            Some(sdk) => {
                let session_status = sdk.session_status();
                dict.set("authenticated", session_status.authenticated);
                dict.set("has_valid_token", session_status.has_valid_token);
                dict.set("game_id", &GString::from(&session_status.game_id));
            }
            None => {
                dict.set("authenticated", false);
                dict.set("has_valid_token", false);
                dict.set("game_id", &GString::new());
            }
        }

        dict
    }

    #[func]
    pub fn tick(&mut self, budget_usec: i64) -> VarDictionary {
        let mut dict = VarDictionary::new();

        let outcome: Result<TickResultDict, (i32, GString)> = {
            let guard = self.sdk.lock().unwrap();

            match guard.as_ref() {
                Some(sdk) => {
                    let budget = TickBudget {
                        max_commands: 32,
                        max_timers: 16,
                        max_worker_steps: 32,
                        max_duration: std::time::Duration::from_micros(if budget_usec > 0 {
                            budget_usec as u64
                        } else {
                            16000
                        }),
                    };
                    match sdk.tick(budget) {
                        Ok(result) => Ok(TickResultDict {
                            commands_processed: result.commands_processed as i32,
                            events_emitted: result.events_emitted as i32,
                            timers_executed: result.timers_executed as i32,
                            remaining_command_depth: result.remaining_command_depth as i32,
                            remaining_event_depth: result.remaining_event_depth as i32,
                            has_more_work: result.has_more_work,
                            state_changed: result.state_changed,
                        }),
                        Err(e) => Err(err_code_and_msg(&e)),
                    }
                }
                None => {
                    dict.set("commands_processed", 0i32);
                    dict.set("events_emitted", 0i32);
                    return dict;
                }
            }
        };

        match outcome {
            Ok(result) => {
                dict.set("commands_processed", result.commands_processed);
                dict.set("events_emitted", result.events_emitted);
                dict.set("timers_executed", result.timers_executed);
                dict.set("remaining_command_depth", result.remaining_command_depth);
                dict.set("remaining_event_depth", result.remaining_event_depth);
                dict.set("has_more_work", result.has_more_work);
                dict.set("state_changed", result.state_changed);
                self.signals()
                    .tick_completed()
                    .emit(result.commands_processed, result.events_emitted);
            }
            Err((code, msg)) => {
                dict.set("error_code", code);
                dict.set("error_message", &msg.clone());
                dict.set("commands_processed", 0i32);
                dict.set("events_emitted", 0i32);
                self.signals().sdk_error().emit(code, &msg.clone());
            }
        }

        dict
    }

    #[func]
    pub fn get_diagnostics(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();

        let guard = self.sdk.lock().unwrap();

        match guard.as_ref() {
            Some(sdk) => {
                let diagnostics = sdk.diagnostics_json();
                if let Some(obj) = diagnostics.as_object() {
                    for (key, value) in obj {
                        let godot_val: Variant = match value {
                            serde_json::Value::String(s) => GString::from(s.as_str()).to_variant(),
                            serde_json::Value::Number(n) => {
                                if let Some(i) = n.as_i64() {
                                    i.to_variant()
                                } else if let Some(f) = n.as_f64() {
                                    f.to_variant()
                                } else {
                                    0i64.to_variant()
                                }
                            }
                            serde_json::Value::Bool(b) => b.to_variant(),
                            serde_json::Value::Null => 0i64.to_variant(),
                            serde_json::Value::Array(arr) => {
                                let list: Vec<String> = arr
                                    .iter()
                                    .filter_map(|v| v.as_str().map(String::from))
                                    .collect();
                                GString::from(&list.join(", ")).to_variant()
                            }
                            serde_json::Value::Object(_) => {
                                GString::from(&value.to_string()).to_variant()
                            }
                        };
                        dict.set(&GString::from(key), &godot_val);
                    }
                }
            }
            None => {
                dict.set("status", &GString::from("inactive"));
            }
        }

        dict
    }

    #[func]
    pub fn get_version(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        dict.set("sdk_version", &GString::from(musterbox_sdk::SDK_VERSION));
        dict.set("abi_major", musterbox_sdk::ABI_VERSION_MAJOR as i32);
        dict.set("abi_minor", musterbox_sdk::ABI_VERSION_MINOR as i32);
        dict.set("abi_patch", musterbox_sdk::ABI_VERSION_PATCH as i32);
        dict
    }

    #[func]
    pub fn check_environment_integrity(&self) -> VarDictionary {
        let result = musterbox_ffi::security::check_environment_integrity();
        let mut dict = VarDictionary::new();
        dict.set("ok", result.safe);
        dict.set("level", &GString::from(result.level));
        dict.set(
            "platform",
            &GString::from(musterbox_ffi::security::platform()),
        );
        let mut risks = Array::<Variant>::new();
        for risk in &result.risks {
            let mut risk_dict = VarDictionary::new();
            risk_dict.set("name", &GString::from(risk.name));
            risk_dict.set("detail", &GString::from(&risk.detail));
            risk_dict.set("supported", risk.supported);
            risk_dict.set("detected", risk.detected);
            risks.push(&risk_dict.to_variant());
        }
        dict.set("risks", &risks);
        dict
    }

    #[func]
    pub fn start_wallet_stream(&mut self, access_token: GString) -> i32 {
        let outcome: Result<bool, (i32, GString)> = {
            let guard = self.sdk.lock().unwrap();
            match guard.as_ref() {
                Some(sdk) => {
                    let token = access_token.to_string();
                    let token = if token.is_empty() {
                        None
                    } else {
                        Some(token.as_str())
                    };
                    Ok(sdk.start_wallet_stream(token))
                }
                None => Err((1, GString::from("SDK not initialized"))),
            }
        };

        match outcome {
            Ok(_) => 0,
            Err((code, msg)) => {
                self.signals().sdk_error().emit(code, &msg.clone());
                code
            }
        }
    }

    #[func]
    pub fn stop_wallet_stream(&mut self) -> i32 {
        let outcome: Result<bool, (i32, GString)> = {
            let guard = self.sdk.lock().unwrap();
            match guard.as_ref() {
                Some(sdk) => Ok(sdk.stop_wallet_stream()),
                None => Err((1, GString::from("SDK not initialized"))),
            }
        };

        match outcome {
            Ok(_) => 0,
            Err((code, msg)) => {
                self.signals().sdk_error().emit(code, &msg.clone());
                code
            }
        }
    }

    #[func]
    pub fn poll_wallet_updates(&mut self, max_count: i32) -> Array<VarDictionary> {
        let mut result = Array::<VarDictionary>::new();

        let updates: Vec<musterbox_sdk::WalletUpdate> = {
            let guard = self.sdk.lock().unwrap();
            match guard.as_ref() {
                Some(sdk) => {
                    let count = if max_count > 0 { max_count as usize } else { 0 };
                    sdk.poll_wallet_updates(count)
                }
                None => return result,
            }
        };

        for update in &updates {
            let mut dict = VarDictionary::new();
            dict.set("event_type", &GString::from(&update.event_type));
            dict.set("payload", &GString::from(&update.payload.to_string()));
            dict.set("timestamp_ms", update.received_at_ms as i64);
            self.signals()
                .wallet_balance_updated()
                .emit(&GString::from(&update.event_type));
            result.push(&dict);
        }

        result
    }

    #[func]
    pub fn get_wallet_stream_state(&self) -> i32 {
        let guard = self.sdk.lock().unwrap();
        match guard.as_ref() {
            Some(sdk) => match sdk.wallet_stream_state() {
                WalletStreamState::Stopped => 0,
                WalletStreamState::Connecting => 1,
                WalletStreamState::Connected => 2,
                WalletStreamState::Failed => 3,
            },
            None => 0,
        }
    }

    #[signal]
    pub fn sdk_initialized();

    #[signal]
    pub fn sdk_started();

    #[signal]
    pub fn sdk_stopped();

    #[signal]
    pub fn sdk_error(error_code: i32, message: GString);

    #[signal]
    pub fn event_received(event_type: GString, payload: PackedByteArray, timestamp_ms: i64);

    #[signal]
    pub fn session_changed(authenticated: bool);

    #[signal]
    pub fn wallet_balance_updated(event_type: GString);

    #[signal]
    pub fn tick_completed(commands_processed: i32, events_emitted: i32);
}

struct TickResultDict {
    commands_processed: i32,
    events_emitted: i32,
    timers_executed: i32,
    remaining_command_depth: i32,
    remaining_event_depth: i32,
    has_more_work: bool,
    state_changed: bool,
}

#[godot_api]
impl INode for MusterBoxNode {
    fn init(base: Base<Node>) -> Self {
        Self {
            base,
            sdk: Mutex::new(None),
            config_resource: None,
        }
    }
}
