use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::redact::RedactedToken;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionCredentials {
    pub access_token: String,
    pub refresh_token: String,
    pub resume_token: Option<String>,
    pub game_id: String,
    pub session_id: Uuid,
    pub issued_at_ms: u64,
    pub access_token_expires_at_ms: u64,
    pub refresh_token_expires_at_ms: u64,
}

impl SessionCredentials {
    pub fn new(
        access_token: String,
        refresh_token: String,
        resume_token: Option<String>,
        game_id: String,
        access_token_lifetime_ms: u64,
        refresh_token_lifetime_ms: u64,
    ) -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        Self {
            access_token,
            refresh_token,
            resume_token,
            game_id,
            session_id: Uuid::new_v4(),
            issued_at_ms: now,
            access_token_expires_at_ms: now.saturating_add(access_token_lifetime_ms),
            refresh_token_expires_at_ms: now.saturating_add(refresh_token_lifetime_ms),
        }
    }

    pub fn access_token_expired(&self) -> bool {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        now >= self.access_token_expires_at_ms
    }

    pub fn refresh_token_expired(&self) -> bool {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        now >= self.refresh_token_expires_at_ms
    }

    pub fn access_token_ttl_ms(&self) -> u64 {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        self.access_token_expires_at_ms.saturating_sub(now)
    }

    pub fn should_refresh(&self, threshold_pct: u8) -> bool {
        if self.access_token_expired() {
            return true;
        }
        let total_lifetime = self
            .access_token_expires_at_ms
            .saturating_sub(self.issued_at_ms);
        let remaining = self.access_token_ttl_ms();
        let threshold_ms = total_lifetime.saturating_mul(u64::from(threshold_pct)) / 100;
        remaining <= threshold_ms
    }

    pub fn debug_safe(&self) -> SafeCredentialsView {
        SafeCredentialsView {
            session_id: self.session_id,
            game_id: self.game_id.clone(),
            access_token: RedactedToken::new(&self.access_token),
            refresh_token: RedactedToken::new(&self.refresh_token),
            resume_token: self.resume_token.as_ref().map(|t| RedactedToken::new(t)),
            issued_at_ms: self.issued_at_ms,
            access_token_expires_at_ms: self.access_token_expires_at_ms,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SafeCredentialsView {
    pub session_id: Uuid,
    pub game_id: String,
    pub access_token: RedactedToken,
    pub refresh_token: RedactedToken,
    pub resume_token: Option<RedactedToken>,
    pub issued_at_ms: u64,
    pub access_token_expires_at_ms: u64,
}
