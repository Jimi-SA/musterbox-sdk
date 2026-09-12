//! Per-entity components.
//!
//! These attach core-owned data to entities; the adapter computes nothing.
//! `MusterBoxPinSession` lets a purchase flow carry its one-time PIN session on
//! an entity (e.g. a purchase-modal entity) between the pre-flight and verify
//! steps.

use bevy_ecs_macros::Component;

use musterbox_sdk::PinSession;

/// Marker component for entities that opt in to MusterBox awareness (pure
/// intent; the adapter never queries it).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MusterBoxSdkAware;

/// Carries the one-time PIN session minted by the core on an entity.
///
/// `PinSession` is a core-owned type (`crates/musterbox-sdk/src/purchase.rs`);
/// the adapter only stores it so game code can drive the verify step.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct MusterBoxPinSession(pub PinSession);

impl MusterBoxPinSession {
    /// Borrow the core-owned PIN session.
    #[must_use]
    pub fn session(&self) -> &PinSession {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_session_wraps_the_core_type() {
        let session = PinSession {
            session_id: "sid-1".into(),
            session_token: "tok-1".into(),
            expires_in_ms: 60_000,
            env_level: "SAFE".into(),
        };
        let component = MusterBoxPinSession(session);
        assert_eq!(component.session().session_id, "sid-1");
        assert_eq!(component.session().env_level, "SAFE");
    }
}
