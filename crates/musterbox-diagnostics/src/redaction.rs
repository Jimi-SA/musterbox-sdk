use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedactionRule {
    pub pattern: String,
    pub replacement: String,
    pub field_patterns: Vec<String>,
}

impl RedactionRule {
    pub fn new(pattern: &str, replacement: &str, field_patterns: &[&str]) -> Self {
        Self {
            pattern: pattern.to_string(),
            replacement: replacement.to_string(),
            field_patterns: field_patterns.iter().map(|s| s.to_string()).collect(),
        }
    }

    pub fn apply(&self, input: &str) -> String {
        if let Ok(re) = regex_lite::Regex::new(&self.pattern) {
            re.replace_all(input, &self.replacement).to_string()
        } else {
            input.to_string()
        }
    }

    pub fn should_redact_field(&self, field_name: &str) -> bool {
        let lower = field_name.to_lowercase();
        self.field_patterns.iter().any(|p| lower.contains(p))
    }
}

pub struct RedactionEngine {
    rules: Vec<RedactionRule>,
    redacted_fields: Vec<String>,
    mask: String,
}

impl Default for RedactionEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl RedactionEngine {
    pub fn new() -> Self {
        let mask = "***REDACTED***".to_string();
        Self {
            rules: Vec::new(),
            redacted_fields: vec![
                "token".to_string(),
                "secret".to_string(),
                "password".to_string(),
                "credential".to_string(),
                "private_key".to_string(),
                "api_key".to_string(),
                "auth".to_string(),
                "seed".to_string(),
                "mnemonic".to_string(),
                "signature".to_string(),
            ],
            mask,
        }
    }

    pub fn mask(&self) -> &str {
        &self.mask
    }

    pub fn add_rule(&mut self, rule: RedactionRule) {
        self.rules.push(rule);
    }

    pub fn redact_string(&self, input: &str) -> String {
        let mut result = input.to_string();
        for rule in &self.rules {
            result = rule.apply(&result);
        }
        result
    }

    pub fn redact_json_value(&self, value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Object(map) => {
                let keys: Vec<String> = map.keys().cloned().collect();
                for key in keys {
                    if self.is_redacted_field(&key) {
                        if let Some(val) = map.get_mut(&key) {
                            if val.is_string() {
                                *val = serde_json::Value::String(self.mask.clone());
                            }
                        }
                    } else if let Some(val) = map.get_mut(&key) {
                        self.redact_json_value(val);
                    }
                }
            }
            serde_json::Value::Array(arr) => {
                for item in arr.iter_mut() {
                    self.redact_json_value(item);
                }
            }
            _ => {}
        }
    }

    pub fn redact_config(&self, config: &serde_json::Value) -> serde_json::Value {
        let mut cloned = config.clone();
        self.redact_json_value(&mut cloned);
        cloned
    }

    pub fn is_redacted_field(&self, field_name: &str) -> bool {
        let lower = field_name.to_lowercase();
        self.redacted_fields.iter().any(|f| lower.contains(f))
    }

    pub fn add_redacted_field(&mut self, field: &str) {
        self.redacted_fields.push(field.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_redaction_engine() {
        let engine = RedactionEngine::new();
        assert!(engine.is_redacted_field("api_key"));
        assert!(engine.is_redacted_field("access_token"));
        assert!(engine.is_redacted_field("password_hash"));
        assert!(!engine.is_redacted_field("game_id"));
        assert!(!engine.is_redacted_field("display_name"));
    }

    #[test]
    fn test_redact_json_value() {
        let engine = RedactionEngine::new();
        let mut value = serde_json::json!({
            "game_id": "my-game",
            "api_key": "sk-1234567890abcdef",
            "nested": {
                "token": "eyJhbGciOiJIUzI1NiJ9.xxx",
                "display_name": "My Game"
            }
        });
        engine.redact_json_value(&mut value);
        assert_eq!(value["game_id"], "my-game");
        assert_eq!(value["api_key"], "***REDACTED***");
        assert_eq!(value["nested"]["token"], "***REDACTED***");
        assert_eq!(value["nested"]["display_name"], "My Game");
    }

    #[test]
    fn test_custom_rule() {
        let mut engine = RedactionEngine::new();
        engine.add_rule(RedactionRule::new(
            r"\b\d{4}-\d{4}-\d{4}-\d{4}\b",
            "****-****-****-****",
            &["card"],
        ));
        let redacted = engine.redact_string("My card: 1234-5678-9012-3456");
        assert!(redacted.contains("****-****-****-****"));
    }
}
