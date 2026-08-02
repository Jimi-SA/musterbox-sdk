const REDACTED: &str = "[REDACTED]";

const SENSITIVE_HEADERS: &[&str] = &[
    "authorization",
    "cookie",
    "set-cookie",
    "x-api-key",
    "x-auth-token",
    "proxy-authorization",
];

const SENSITIVE_BODY_FIELDS: &[&str] = &[
    "token",
    "access_token",
    "refresh_token",
    "secret",
    "password",
    "passphrase",
    "api_key",
    "apiKey",
    "private_key",
    "privateKey",
    "client_secret",
    "clientSecret",
    "authorization_code",
    "auth_code",
    "credential",
    "credentials",
];

pub fn redact_header_value(name: &str, value: &str) -> String {
    if SENSITIVE_HEADERS
        .iter()
        .any(|h| name.eq_ignore_ascii_case(h))
    {
        REDACTED.to_string()
    } else {
        value.to_string()
    }
}

pub fn redact_url(url: &str) -> String {
    if let Some(at_pos) = url.find('@') {
        if let Some(colon_pos) = url.find("://") {
            let scheme_end = colon_pos + 3;
            let before_at = &url[scheme_end..at_pos];
            let after_at = &url[at_pos + 1..];
            if before_at.contains(':') {
                format!("{}[REDACTED]:[REDACTED]@{}", &url[..scheme_end], after_at)
            } else if !before_at.is_empty() {
                format!("{}[REDACTED]@{}", &url[..scheme_end], after_at)
            } else {
                url.to_string()
            }
        } else {
            url.to_string()
        }
    } else {
        url.to_string()
    }
}

pub fn redact_json_body(body: &serde_json::Value) -> serde_json::Value {
    match body {
        serde_json::Value::Object(map) => {
            let mut redacted = serde_json::Map::new();
            for (k, v) in map {
                if SENSITIVE_BODY_FIELDS.iter().any(|f| k == *f) {
                    redacted.insert(k.clone(), serde_json::Value::String(REDACTED.to_string()));
                } else {
                    redacted.insert(k.clone(), redact_json_body(v));
                }
            }
            serde_json::Value::Object(redacted)
        }
        serde_json::Value::Array(arr) => {
            serde_json::Value::Array(arr.iter().map(redact_json_body).collect())
        }
        other => other.clone(),
    }
}

pub fn safe_log_body(body: &[u8]) -> String {
    match serde_json::from_slice::<serde_json::Value>(body) {
        Ok(val) => {
            let redacted = redact_json_body(&val);
            serde_json::to_string(&redacted).unwrap_or_else(|_| REDACTED.to_string())
        }
        Err(_) => String::from_utf8_lossy(body)
            .chars()
            .map(|c| {
                if c.is_control() && c != '\n' && c != '\r' && c != '\t' {
                    '?'
                } else {
                    c
                }
            })
            .collect::<String>(),
    }
}

pub fn should_redact_body(method: &reqwest::Method) -> bool {
    matches!(
        *method,
        reqwest::Method::POST | reqwest::Method::PUT | reqwest::Method::PATCH
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_authorization_header() {
        assert_eq!(
            redact_header_value("authorization", "Bearer secret123"),
            REDACTED
        );
    }

    #[test]
    fn redacts_authorization_case_insensitive() {
        assert_eq!(
            redact_header_value("Authorization", "Bearer secret123"),
            REDACTED
        );
    }

    #[test]
    fn preserves_safe_header() {
        assert_eq!(
            redact_header_value("content-type", "application/json"),
            "application/json"
        );
    }

    #[test]
    fn redacts_token_in_json() {
        let body = serde_json::json!({"token": "abc123", "game_id": "game-1"});
        let redacted = redact_json_body(&body);
        assert_eq!(redacted["token"], "[REDACTED]");
        assert_eq!(redacted["game_id"], "game-1");
    }

    #[test]
    fn redacts_nested_secret() {
        let body = serde_json::json!({"nested": {"api_key": "sk-123", "name": "test"}});
        let redacted = redact_json_body(&body);
        assert_eq!(redacted["nested"]["api_key"], "[REDACTED]");
        assert_eq!(redacted["nested"]["name"], "test");
    }

    #[test]
    fn redacts_body_bytes() {
        let body = br#"{"token":"secret","name":"test"}"#;
        let logged = safe_log_body(body);
        assert!(!logged.contains("secret"));
        assert!(logged.contains("[REDACTED]"));
    }

    #[test]
    fn handles_non_utf8_body() {
        let body = &[0xFF, 0xFE, 0x00];
        let logged = safe_log_body(body);
        assert!(!logged.is_empty());
    }

    #[test]
    fn redacts_url_with_password() {
        let url = "https://user:pass@api.example.com/v1/health";
        let redacted = redact_url(url);
        assert!(!redacted.contains("pass"));
        assert!(redacted.contains("[REDACTED]"));
    }
}
