use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResumeToken {
    pub token_id: Uuid,
    pub session_id: Uuid,
    pub issued_at_ms: u64,
    pub expires_at_ms: u64,
    pub last_inbound_seq: u64,
    pub last_outbound_seq: u64,
    pub signature: Vec<u8>,
}

impl ResumeToken {
    pub fn is_expired(&self) -> bool {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        now >= self.expires_at_ms
    }

    pub fn ttl_ms(&self) -> u64 {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        self.expires_at_ms.saturating_sub(now)
    }
}

#[derive(Debug, Clone, Default)]
pub struct ResumeState {
    pub token: Option<ResumeToken>,
    pub last_inbound_seq: u64,
    pub last_outbound_seq: u64,
    pub resume_attempts: u32,
}

impl ResumeState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_sequence(&mut self, inbound_seq: u64, outbound_seq: u64) {
        self.last_inbound_seq = inbound_seq;
        self.last_outbound_seq = outbound_seq;
    }

    pub fn set_token(&mut self, token: ResumeToken) {
        self.token = Some(token);
    }

    pub fn clear_token(&mut self) {
        self.token = None;
    }

    pub fn has_valid_token(&self) -> bool {
        self.token.as_ref().is_some_and(|t| !t.is_expired())
    }

    pub fn increment_attempt(&mut self) {
        self.resume_attempts += 1;
    }

    pub fn reset_attempts(&mut self) {
        self.resume_attempts = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
    }

    fn sample_token() -> ResumeToken {
        let now = now_ms();
        ResumeToken {
            token_id: Uuid::new_v4(),
            session_id: Uuid::new_v4(),
            issued_at_ms: now,
            expires_at_ms: now + 300_000,
            last_inbound_seq: 42,
            last_outbound_seq: 37,
            signature: vec![0u8; 32],
        }
    }

    #[test]
    fn token_not_expired_when_recent() {
        let token = sample_token();
        assert!(!token.is_expired());
    }

    #[test]
    fn token_expired_when_past_expiry() {
        let token = ResumeToken {
            expires_at_ms: 1,
            ..sample_token()
        };
        assert!(token.is_expired());
    }

    #[test]
    fn resume_state_tracks_sequences() {
        let mut state = ResumeState::new();
        assert_eq!(state.last_inbound_seq, 0);
        state.record_sequence(42, 37);
        assert_eq!(state.last_inbound_seq, 42);
        assert_eq!(state.last_outbound_seq, 37);
    }

    #[test]
    fn resume_state_valid_token() {
        let mut state = ResumeState::new();
        assert!(!state.has_valid_token());
        state.set_token(sample_token());
        assert!(state.has_valid_token());
    }

    #[test]
    fn resume_state_invalid_token() {
        let mut state = ResumeState::new();
        let token = ResumeToken {
            expires_at_ms: 1,
            ..sample_token()
        };
        state.set_token(token);
        assert!(!state.has_valid_token());
    }

    #[test]
    fn clear_token() {
        let mut state = ResumeState::new();
        state.set_token(sample_token());
        assert!(state.has_valid_token());
        state.clear_token();
        assert!(!state.has_valid_token());
    }

    #[test]
    fn increment_and_reset_attempts() {
        let mut state = ResumeState::new();
        assert_eq!(state.resume_attempts, 0);
        state.increment_attempt();
        assert_eq!(state.resume_attempts, 1);
        state.increment_attempt();
        assert_eq!(state.resume_attempts, 2);
        state.reset_attempts();
        assert_eq!(state.resume_attempts, 0);
    }
}
