use std::fmt;

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct RedactedToken(String);

impl RedactedToken {
    pub fn new(token: &str) -> Self {
        if token.is_empty() {
            Self(String::new())
        } else if token.len() <= 8 {
            Self("[REDACTED]".to_string())
        } else {
            let prefix: String = token.chars().take(4).collect();
            Self(format!("{prefix}...[REDACTED]"))
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Display for RedactedToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_empty() {
            write!(f, "[EMPTY]")
        } else {
            f.write_str("[REDACTED]")
        }
    }
}

pub fn redact_token(token: &str) -> String {
    if token.is_empty() {
        return String::new();
    }
    if token.len() <= 8 {
        return "[REDACTED]".to_string();
    }
    let prefix: String = token.chars().take(4).collect();
    format!("{prefix}...[REDACTED]")
}

pub fn redact_token_debug(token: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "\"{}\"", redact_token(token))
}

pub fn is_sensitive_field(name: &str) -> bool {
    matches!(
        name,
        "token"
            | "access_token"
            | "refresh_token"
            | "resume_token"
            | "secret"
            | "password"
            | "credential"
            | "authorization"
            | "api_key"
            | "apikey"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_token() {
        let r = RedactedToken::new("");
        assert!(r.is_empty());
        assert_eq!(format!("{r}"), "[EMPTY]");
    }

    #[test]
    fn short_token_fully_redacted() {
        let r = RedactedToken::new("abc123");
        assert_eq!(format!("{r}"), "[REDACTED]");
    }

    #[test]
    fn long_token_shows_prefix() {
        let r = RedactedToken::new("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0");
        let display = format!("{r}");
        assert!(display.contains("[REDACTED]"));
        assert!(!display.contains("eyJhbGci"));
    }

    #[test]
    fn redact_token_function() {
        let result = redact_token("secret-token-value");
        assert!(result.contains("[REDACTED]"));
        assert!(!result.contains("secret-token-value"));
    }

    #[test]
    fn sensitive_fields() {
        assert!(is_sensitive_field("token"));
        assert!(is_sensitive_field("access_token"));
        assert!(is_sensitive_field("resume_token"));
        assert!(is_sensitive_field("password"));
        assert!(!is_sensitive_field("game_id"));
        assert!(!is_sensitive_field("session_id"));
    }
}
