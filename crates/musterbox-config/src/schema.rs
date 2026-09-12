//! JSON Schema generation for configuration validation.

/// JSON Schema draft used.
pub const SCHEMA_DRAFT: &str = "https://json-schema.org/draft/2020-12/schema";

/// Generate the JSON Schema for `musterbox.toml`.
///
/// The schema describes the expected configuration structure,
/// including types, defaults, enums, and numeric boundaries.
#[allow(clippy::too_many_lines)]
#[must_use]
pub fn generate_schema() -> serde_json::Value {
    serde_json::json!({
        "$schema": SCHEMA_DRAFT,
        "$id": "https://sdk.musterbox.io/schemas/musterbox-config.schema.json",
        "title": "MusterBox SDK Configuration",
        "description": "Configuration manifest for the MusterBox cross-engine SDK.",
        "type": "object",
        "required": ["schema_version", "game"],
        "properties": {
            "schema_version": {
                "type": "integer",
                "description": "Configuration schema version.",
                "const": 1
            },
            "game": {
                "type": "object",
                "description": "Game identification and environment.",
                "required": ["game_id"],
                "properties": {
                    "game_id": {
                        "type": "string",
                        "description": "Public game identifier (not a secret).",
                        "minLength": 1,
                        "maxLength": 128,
                        "pattern": "^[a-zA-Z0-9_-]+$"
                    },
                    "display_name": {
                        "type": "string",
                        "description": "Human-readable game name.",
                        "default": ""
                    },
                    "environment": {
                        "type": "string",
                        "description": "Deployment environment.",
                        "enum": ["local", "sandbox", "staging", "production"],
                        "default": "sandbox"
                    }
                }
            },
            "sdk": {
                "type": "object",
                "description": "SDK runtime configuration.",
                "properties": {
                    "log_level": {
                        "type": "string",
                        "description": "Log level for SDK output.",
                        "enum": ["off", "error", "warn", "info", "debug", "trace"],
                        "default": "info"
                    },
                    "offline_buffering": {
                        "type": "boolean",
                        "description": "Buffer events when offline.",
                        "default": true
                    },
                    "event_queue_capacity": {
                        "type": "integer",
                        "description": "Maximum events in the in-memory queue.",
                        "minimum": 1,
                        "default": 1000
                    },
                    "shutdown_timeout_ms": {
                        "type": "integer",
                        "description": "Graceful shutdown timeout (ms).",
                        "minimum": 1,
                        "default": 5000
                    }
                }
            },
            "session": {
                "type": "object",
                "description": "Session security configuration.",
                "properties": {
                    "token_refresh_threshold_percent": {
                        "type": "integer",
                        "description": "Percentage of token lifetime before refresh is triggered.",
                        "minimum": 1,
                        "maximum": 99,
                        "default": 80
                    },
                    "credential_store_type": {
                        "type": "string",
                        "description": "Type of credential store.",
                        "enum": ["in_memory"],
                        "default": "in_memory"
                    }
                }
            },
            "auth": {
                "type": "object",
                "description": "Authentication configuration.",
                "properties": {
                    "base_url_override": {
                        "type": "string",
                        "description": "Override the backend authentication API base URL.",
                        "pattern": "^(https?://).+",
                        "format": "uri"
                    },
                    "device_id": {
                        "type": "string",
                        "description": "Default device identifier sent with login/refresh/logout requests."
                    },
                    "device_name": {
                        "type": "string",
                        "description": "Default human-readable device name."
                    },
                    "device_os": {
                        "type": "string",
                        "description": "Default device OS description."
                    },
                    "location": {
                        "type": "string",
                        "description": "Default location sent with login requests."
                    },
                    "one_click": {
                        "type": "boolean",
                        "description": "Request a persistent (offline) refresh token.",
                        "default": false
                    },
                    "clock_skew_grace_ms": {
                        "type": "integer",
                        "description": "Clock-skew grace applied to JWT exp claims (ms).",
                        "minimum": 0,
                        "default": 30000
                    }
                }
            },
            "websocket": {
                "type": "object",
                "description": "WebSocket connection configuration.",
                "properties": {
                    "url_override": {
                        "type": "string",
                        "description": "Override the default WebSocket endpoint."
                    },
                    "wallet_url_override": {
                        "type": "string",
                        "description": "Override the default wallet WebSocket endpoint."
                    },
                    "connect_timeout_ms": {
                        "type": "integer",
                        "description": "WebSocket connection timeout (ms).",
                        "minimum": 1,
                        "default": 5000
                    },
                    "heartbeat_interval_ms": {
                        "type": "integer",
                        "description": "Heartbeat interval (ms).",
                        "minimum": 1,
                        "default": 30000
                    },
                    "heartbeat_timeout_ms": {
                        "type": "integer",
                        "description": "Heartbeat timeout (ms).",
                        "minimum": 1,
                        "default": 10000
                    },
                    "max_missed_heartbeats": {
                        "type": "integer",
                        "description": "Reconnect after this many missed heartbeats.",
                        "minimum": 1,
                        "default": 3
                    },
                    "reconnect_delay_ms": {
                        "type": "integer",
                        "description": "Delay between reconnects (ms).",
                        "minimum": 0,
                        "default": 1000
                    },
                    "max_reconnect_attempts": {
                        "type": "integer",
                        "description": "Maximum reconnect attempts.",
                        "minimum": 0,
                        "default": 3
                    },
                    "resume_lifetime_secs": {
                        "type": "integer",
                        "description": "Session resume lifetime (s).",
                        "minimum": 0,
                        "default": 300
                    }
                }
            },
            "transport": {
                "type": "object",
                "description": "Transport policy configuration for control-plane HTTP requests.",
                "properties": {
                    "request_timeout_ms": {
                        "type": "integer",
                        "description": "Per-request timeout (ms).",
                        "minimum": 1,
                        "default": 10000
                    },
                    "connect_timeout_ms": {
                        "type": "integer",
                        "description": "Connection timeout (ms).",
                        "minimum": 1,
                        "default": 10000
                    },
                    "max_retry_attempts": {
                        "type": "integer",
                        "description": "Maximum retry attempts.",
                        "minimum": 0,
                        "default": 5
                    },
                    "retry_base_delay_ms": {
                        "type": "integer",
                        "description": "Base delay between retries (ms).",
                        "minimum": 0,
                        "default": 500
                    },
                    "retry_max_delay_ms": {
                        "type": "integer",
                        "description": "Maximum delay between retries (ms).",
                        "minimum": 0,
                        "default": 30000
                    }
                }
            },
            "events": {
                "type": "object",
                "description": "Event pipeline configuration.",
                "properties": {
                    "batch_size": {
                        "type": "integer",
                        "description": "Events to batch before flushing.",
                        "minimum": 1,
                        "default": 25
                    },
                    "flush_interval_ms": {
                        "type": "integer",
                        "description": "Interval between flushes (ms).",
                        "minimum": 0,
                        "default": 1000
                    },
                    "max_event_size_bytes": {
                        "type": "integer",
                        "description": "Maximum event size (bytes).",
                        "minimum": 1,
                        "default": 65536
                    }
                }
            },
            "diagnostics": {
                "type": "object",
                "description": "Diagnostic configuration.",
                "properties": {
                    "enabled": {
                        "type": "boolean",
                        "description": "Whether diagnostics are enabled.",
                        "default": true
                    },
                    "include_platform_info": {
                        "type": "boolean",
                        "description": "Include platform information.",
                        "default": true
                    },
                    "include_engine_info": {
                        "type": "boolean",
                        "description": "Include engine information.",
                        "default": true
                    }
                }
            }
        },
        "additionalProperties": false
    })
}

/// Get the schema as a formatted JSON string.
///
/// # Panics
///
/// Panics if the hardcoded schema fails to serialize, which should never happen.
#[must_use]
pub fn schema_json() -> String {
    let schema = generate_schema();
    #[allow(clippy::expect_used)]
    serde_json::to_string_pretty(&schema).expect("hardcoded schema should serialize")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_is_valid_json() {
        let schema = generate_schema();
        assert!(schema.is_object());
    }

    #[test]
    #[allow(clippy::unwrap_used)]
    fn schema_has_required_fields() {
        let schema = generate_schema();
        let required = schema["required"].as_array().unwrap();
        assert!(required.contains(&serde_json::json!("schema_version")));
        assert!(required.contains(&serde_json::json!("game")));
    }

    #[test]
    fn schema_json_is_pretty() {
        let json = schema_json();
        assert!(json.contains('\n'));
    }
}
