use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A registered message kind with its metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageRegistration {
    /// The message kind identifier (e.g., "sdk.initialize").
    pub kind: String,

    /// The message category.
    pub category: String,

    /// Description of the message.
    pub description: String,

    /// Required fields in the payload.
    pub required_fields: Vec<String>,

    /// Optional fields in the payload.
    pub optional_fields: Vec<String>,

    /// Whether this message requires a response.
    pub requires_response: bool,

    /// Maximum payload size in bytes.
    pub max_payload_size: usize,
}

/// Registry of all known message kinds.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageRegistry {
    /// Registered message kinds.
    registrations: HashMap<String, MessageRegistration>,
}

impl MessageRegistry {
    /// Creates an empty registry.
    pub fn new() -> Self {
        Self {
            registrations: HashMap::new(),
        }
    }

    /// Registers a new message kind.
    pub fn register(&mut self, registration: MessageRegistration) {
        self.registrations
            .insert(registration.kind.clone(), registration);
    }

    /// Checks if a message kind is registered.
    pub fn is_registered(&self, kind: &str) -> bool {
        self.registrations.contains_key(kind)
    }

    /// Gets the registration for a message kind.
    pub fn get(&self, kind: &str) -> Option<&MessageRegistration> {
        self.registrations.get(kind)
    }

    /// Returns all registered message kinds.
    pub fn kinds(&self) -> Vec<&str> {
        self.registrations.keys().map(|s| s.as_str()).collect()
    }

    /// Returns all registrations.
    pub fn registrations(&self) -> &HashMap<String, MessageRegistration> {
        &self.registrations
    }

    /// Validates that a message kind is registered and returns its registration.
    pub fn validate_kind(&self, kind: &str) -> Result<&MessageRegistration, String> {
        self.get(kind)
            .ok_or_else(|| format!("Unknown message kind: {}", kind))
    }
}

impl Default for MessageRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Build the default protocol registry with all known message kinds.
pub fn build_default_registry() -> MessageRegistry {
    let mut registry = MessageRegistry::new();

    // Command messages
    registry.register(MessageRegistration {
        kind: "sdk.initialize".to_string(),
        category: "command".to_string(),
        description: "Initialize the SDK instance".to_string(),
        required_fields: vec!["version".to_string()],
        optional_fields: vec!["capabilities".to_string()],
        requires_response: true,
        max_payload_size: 4096,
    });

    registry.register(MessageRegistration {
        kind: "session.open".to_string(),
        category: "command".to_string(),
        description: "Open a new session".to_string(),
        required_fields: vec!["session_id".to_string()],
        optional_fields: vec!["game_id".to_string()],
        requires_response: true,
        max_payload_size: 4096,
    });

    registry.register(MessageRegistration {
        kind: "session.close".to_string(),
        category: "command".to_string(),
        description: "Close an existing session".to_string(),
        required_fields: vec!["session_id".to_string()],
        optional_fields: vec![],
        requires_response: true,
        max_payload_size: 2048,
    });

    registry.register(MessageRegistration {
        kind: "event.submit".to_string(),
        category: "command".to_string(),
        description: "Submit gameplay events".to_string(),
        required_fields: vec!["events".to_string()],
        optional_fields: vec!["batch_id".to_string()],
        requires_response: true,
        max_payload_size: 65536,
    });

    registry.register(MessageRegistration {
        kind: "flush".to_string(),
        category: "command".to_string(),
        description: "Flush buffered events".to_string(),
        required_fields: vec![],
        optional_fields: vec!["force".to_string()],
        requires_response: true,
        max_payload_size: 2048,
    });

    registry.register(MessageRegistration {
        kind: "health.check".to_string(),
        category: "command".to_string(),
        description: "Check SDK health status".to_string(),
        required_fields: vec![],
        optional_fields: vec![],
        requires_response: true,
        max_payload_size: 1024,
    });

    registry.register(MessageRegistration {
        kind: "compatibility.check".to_string(),
        category: "command".to_string(),
        description: "Check compatibility with remote".to_string(),
        required_fields: vec!["capabilities".to_string()],
        optional_fields: vec![],
        requires_response: true,
        max_payload_size: 4096,
    });

    // Event messages
    let event_kinds = vec![
        "game.created",
        "game.updated",
        "game.published",
        "player.joined",
        "player.left",
        "match.created",
        "match.started",
        "match.completed",
        "match.cancelled",
        "tournament.created",
        "tournament.started",
        "tournament.completed",
        "squad.created",
        "squad.joined",
        "squad.left",
        "sdk.initialized",
        "session.opened",
        "session.closed",
        "event.buffered",
        "event.flushed",
    ];

    for kind in event_kinds {
        registry.register(MessageRegistration {
            kind: kind.to_string(),
            category: "event".to_string(),
            description: format!("{} event", kind),
            required_fields: vec![],
            optional_fields: vec!["metadata".to_string()],
            requires_response: false,
            max_payload_size: 8192,
        });
    }

    // Response messages
    let response_kinds = vec![
        "sdk.initialize.accepted",
        "session.open.accepted",
        "session.close.accepted",
        "event.submit.accepted",
        "flush.accepted",
        "health.check.ok",
        "compatibility.check.result",
    ];

    for kind in response_kinds {
        registry.register(MessageRegistration {
            kind: kind.to_string(),
            category: "response".to_string(),
            description: format!("{} response", kind),
            required_fields: vec!["status".to_string()],
            optional_fields: vec!["details".to_string()],
            requires_response: false,
            max_payload_size: 4096,
        });
    }

    registry
}

/// Maximum number of message kinds in the registry.
pub const MAX_REGISTERED_KINDS: usize = 256;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_message_registry_new() {
        let registry = MessageRegistry::new();
        assert!(registry.kinds().is_empty());
    }

    #[test]
    fn test_message_registry_register() {
        let mut registry = MessageRegistry::new();
        registry.register(MessageRegistration {
            kind: "test.message".to_string(),
            category: "command".to_string(),
            description: "Test message".to_string(),
            required_fields: vec![],
            optional_fields: vec![],
            requires_response: false,
            max_payload_size: 1024,
        });
        assert!(registry.is_registered("test.message"));
        assert!(!registry.is_registered("unknown.message"));
    }

    #[test]
    fn test_message_registry_get() {
        let mut registry = MessageRegistry::new();
        registry.register(MessageRegistration {
            kind: "test.message".to_string(),
            category: "command".to_string(),
            description: "Test message".to_string(),
            required_fields: vec!["field1".to_string()],
            optional_fields: vec!["field2".to_string()],
            requires_response: true,
            max_payload_size: 2048,
        });

        let reg = registry.get("test.message").unwrap();
        assert_eq!(reg.kind, "test.message");
        assert_eq!(reg.category, "command");
        assert!(reg.requires_response);
        assert_eq!(reg.max_payload_size, 2048);
    }

    #[test]
    fn test_message_registry_kinds() {
        let mut registry = MessageRegistry::new();
        registry.register(MessageRegistration {
            kind: "a".to_string(),
            category: "command".to_string(),
            description: "A".to_string(),
            required_fields: vec![],
            optional_fields: vec![],
            requires_response: false,
            max_payload_size: 1024,
        });
        registry.register(MessageRegistration {
            kind: "b".to_string(),
            category: "event".to_string(),
            description: "B".to_string(),
            required_fields: vec![],
            optional_fields: vec![],
            requires_response: false,
            max_payload_size: 1024,
        });

        let kinds = registry.kinds();
        assert_eq!(kinds.len(), 2);
        assert!(kinds.contains(&"a"));
        assert!(kinds.contains(&"b"));
    }

    #[test]
    fn test_message_registry_validate_kind() {
        let mut registry = MessageRegistry::new();
        registry.register(MessageRegistration {
            kind: "valid.message".to_string(),
            category: "command".to_string(),
            description: "Valid".to_string(),
            required_fields: vec![],
            optional_fields: vec![],
            requires_response: false,
            max_payload_size: 1024,
        });

        assert!(registry.validate_kind("valid.message").is_ok());
        assert!(registry.validate_kind("invalid.message").is_err());
    }

    #[test]
    fn test_build_default_registry() {
        let registry = build_default_registry();
        assert!(registry.is_registered("sdk.initialize"));
        assert!(registry.is_registered("session.open"));
        assert!(registry.is_registered("game.created"));
        assert!(registry.is_registered("sdk.initialize.accepted"));
    }

    #[test]
    fn test_default_registry_command_kinds() {
        let registry = build_default_registry();
        let command_kinds: Vec<&str> = registry
            .registrations()
            .values()
            .filter(|r| r.category == "command")
            .map(|r| r.kind.as_str())
            .collect();
        assert!(command_kinds.contains(&"sdk.initialize"));
        assert!(command_kinds.contains(&"session.open"));
        assert!(command_kinds.contains(&"event.submit"));
    }

    #[test]
    fn test_default_registry_event_kinds() {
        let registry = build_default_registry();
        let event_kinds: Vec<&str> = registry
            .registrations()
            .values()
            .filter(|r| r.category == "event")
            .map(|r| r.kind.as_str())
            .collect();
        assert!(event_kinds.contains(&"game.created"));
        assert!(event_kinds.contains(&"player.joined"));
        assert!(event_kinds.contains(&"match.started"));
    }

    #[test]
    fn test_default_registry_response_kinds() {
        let registry = build_default_registry();
        let response_kinds: Vec<&str> = registry
            .registrations()
            .values()
            .filter(|r| r.category == "response")
            .map(|r| r.kind.as_str())
            .collect();
        assert!(response_kinds.contains(&"sdk.initialize.accepted"));
        assert!(response_kinds.contains(&"health.check.ok"));
    }

    #[test]
    fn test_max_registered_kinds() {
        assert_eq!(MAX_REGISTERED_KINDS, 256);
    }
}
