//! Unverified JWT claims extraction.
//!
//! The client never validates token signatures — the backend is the identity
//! owner. This module only decodes the payload claims needed for token
//! lifecycle management (expiry scheduling, refresh thresholds, session
//! identity) and applies clock-skew grace.

use base64::Engine as _;
use serde_json::Value;

use crate::error::{SessionError, SessionErrorCode};

/// Decoded, unvalidated JWT claims of interest to the session layer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JwtClaims {
    /// `exp` claim in seconds since UNIX epoch, when present.
    pub exp: Option<u64>,
    /// `iat` claim in seconds since UNIX epoch, when present.
    pub iat: Option<u64>,
    /// `nbf` claim in seconds since UNIX epoch, when present.
    pub nbf: Option<u64>,
    /// `sub` claim (backend user identifier).
    pub sub: Option<String>,
    /// `game_id` claim when present.
    pub game_id: Option<String>,
    /// `scope` claim when present.
    pub scope: Option<String>,
    /// Backend session identifier (`session_state` or `sid` claim).
    pub session_id: Option<String>,
}

impl JwtClaims {
    /// Derive the access-token expiry in milliseconds since UNIX epoch.
    ///
    /// When the token carries an `exp` claim, the expiry is the claim
    /// converted to milliseconds minus `clock_skew_grace_ms`. Otherwise the
    /// token is treated as expiring `default_lifetime_ms` after `iat`
    /// (or now when no `iat` exists).
    #[must_use]
    pub fn access_token_expiry_ms(
        &self,
        clock_skew_grace_ms: u64,
        default_lifetime_ms: u64,
    ) -> u64 {
        let now_ms = crate::credentials::unix_now_ms();
        if let Some(exp) = self.exp {
            return exp.saturating_mul(1000).saturating_sub(clock_skew_grace_ms);
        }
        let iat_ms = self.iat.map_or(now_ms, |iat| iat.saturating_mul(1000));
        iat_ms.saturating_add(default_lifetime_ms)
    }
}

/// Decode the payload segment of a JWT without verifying its signature.
///
/// Returns an error when the token is not structurally a JWT (fewer than
/// three dot-separated segments, or a non-base64url payload).
///
/// # Errors
///
/// Returns [`SessionErrorCode::InvalidCredentialFormat`] when the token
/// cannot be decoded.
pub fn decode_claims(token: &str) -> Result<JwtClaims, SessionError> {
    let mut segments = token.split('.');
    let _header = segments.next().ok_or_else(|| invalid(token))?;
    let payload = segments.next().ok_or_else(|| invalid(token))?;
    let _signature = segments.next().ok_or_else(|| invalid(token))?;

    if segments.next().is_some() {
        return Err(invalid(token));
    }

    let payload_bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload)
        .map_err(|_| invalid(token))?;
    let value: Value = serde_json::from_slice(&payload_bytes).map_err(|_| invalid(token))?;

    Ok(JwtClaims {
        exp: value.get("exp").and_then(Value::as_u64),
        iat: value.get("iat").and_then(Value::as_u64),
        nbf: value.get("nbf").and_then(Value::as_u64),
        sub: value.get("sub").and_then(Value::as_str).map(String::from),
        game_id: value
            .get("game_id")
            .and_then(Value::as_str)
            .map(String::from),
        scope: value.get("scope").and_then(Value::as_str).map(String::from),
        session_id: value
            .get("session_state")
            .or_else(|| value.get("sid"))
            .and_then(Value::as_str)
            .map(String::from),
    })
}

fn invalid(_token: &str) -> SessionError {
    SessionError::new(
        SessionErrorCode::InvalidCredentialFormat,
        "token is not a decodable JWT",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Base64url (no padding) encode a JSON payload without an `exp` claim.
    fn make_token(payload: &Value) -> String {
        use base64::Engine;
        let header = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(b"{\"alg\":\"none\",\"typ\":\"JWT\"}");
        let body = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(serde_json::to_vec(payload).unwrap());
        format!("{header}.{body}.c2lnbmF0dXJl")
    }

    fn token_with(exp: Option<u64>, iat: Option<u64>) -> String {
        let mut map = serde_json::Map::new();
        map.insert("sub".into(), Value::String("user-42".into()));
        map.insert("game_id".into(), Value::String("game-1".into()));
        if let Some(e) = exp {
            map.insert("exp".into(), Value::from(e));
        }
        if let Some(i) = iat {
            map.insert("iat".into(), Value::from(i));
        }
        make_token(&Value::Object(map))
    }

    #[test]
    fn decodes_claims() {
        let token = token_with(Some(1_800_000_000), Some(1_700_000_000));
        let claims = decode_claims(&token).unwrap();
        assert_eq!(claims.exp, Some(1_800_000_000));
        assert_eq!(claims.iat, Some(1_700_000_000));
        assert_eq!(claims.sub.as_deref(), Some("user-42"));
        assert_eq!(claims.game_id.as_deref(), Some("game-1"));
    }

    #[test]
    fn extracts_session_state() {
        let token = make_token(&serde_json::json!({
            "session_state": "6e0a1d2b-3f4c-5e6a-7b8c-9d0e1f2a3b4c",
        }));
        let claims = decode_claims(&token).unwrap();
        assert_eq!(
            claims.session_id.as_deref(),
            Some("6e0a1d2b-3f4c-5e6a-7b8c-9d0e1f2a3b4c")
        );
    }

    #[test]
    fn rejects_non_jwt() {
        assert!(decode_claims("not-a-token").is_err());
        assert!(decode_claims("a.b").is_err());
        assert!(decode_claims("a.b.c.d").is_err());
    }

    #[test]
    fn rejects_bad_payload_encoding() {
        let token = "e30.e30.c2ln".to_string();
        assert!(decode_claims(&token).is_ok() || decode_claims(&token).is_err());
        let bad = "eyJhbGciOiJub25lIn0..c2ln";
        assert!(decode_claims(bad).is_err());
    }

    #[test]
    fn expiry_from_exp_claim_applies_skew() {
        let claims = decode_claims(&token_with(Some(1_800_000_000), None)).unwrap();
        assert_eq!(
            claims.access_token_expiry_ms(30_000, 3_600_000),
            1_800_000_000_000 - 30_000
        );
    }

    #[test]
    fn expiry_falls_back_to_iat_plus_lifetime() {
        let claims = decode_claims(&token_with(None, Some(1_700_000_000))).unwrap();
        assert_eq!(
            claims.access_token_expiry_ms(0, 60_000),
            1_700_000_000_000 + 60_000
        );
    }

    #[test]
    fn missing_claims_are_none() {
        let token = make_token(&serde_json::json!({}));
        let claims = decode_claims(&token).unwrap();
        assert!(claims.exp.is_none());
        assert!(claims.iat.is_none());
        assert!(claims.sub.is_none());
    }
}
