use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{WsError, WsErrorCode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConnectionState {
    Disconnected,
    Connecting,
    Authenticating,
    Connected,
    Degraded,
    Reconnecting,
    Closing,
    Closed,
}

impl ConnectionState {
    pub fn can_transition_to(self, target: ConnectionState) -> bool {
        matches!(
            (self, target),
            (ConnectionState::Disconnected, ConnectionState::Connecting)
                | (ConnectionState::Disconnected, ConnectionState::Closed)
                | (ConnectionState::Connecting, ConnectionState::Authenticating)
                | (ConnectionState::Connecting, ConnectionState::Disconnected)
                | (ConnectionState::Authenticating, ConnectionState::Connected)
                | (
                    ConnectionState::Authenticating,
                    ConnectionState::Disconnected
                )
                | (ConnectionState::Connected, ConnectionState::Degraded)
                | (ConnectionState::Connected, ConnectionState::Disconnected)
                | (ConnectionState::Connected, ConnectionState::Closing)
                | (ConnectionState::Degraded, ConnectionState::Reconnecting)
                | (ConnectionState::Degraded, ConnectionState::Disconnected)
                | (ConnectionState::Degraded, ConnectionState::Closing)
                | (ConnectionState::Reconnecting, ConnectionState::Connected)
                | (
                    ConnectionState::Reconnecting,
                    ConnectionState::Authenticating
                )
                | (ConnectionState::Reconnecting, ConnectionState::Disconnected)
                | (ConnectionState::Reconnecting, ConnectionState::Closing)
                | (ConnectionState::Closing, ConnectionState::Closed)
                | (ConnectionState::Closing, ConnectionState::Disconnected)
                | (ConnectionState::Closed, ConnectionState::Disconnected)
        )
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, ConnectionState::Closed)
    }

    pub fn is_active(self) -> bool {
        matches!(self, ConnectionState::Connected | ConnectionState::Degraded)
    }
}

impl fmt::Display for ConnectionState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Disconnected => write!(f, "DISCONNECTED"),
            Self::Connecting => write!(f, "CONNECTING"),
            Self::Authenticating => write!(f, "AUTHENTICATING"),
            Self::Connected => write!(f, "CONNECTED"),
            Self::Degraded => write!(f, "DEGRADED"),
            Self::Reconnecting => write!(f, "RECONNECTING"),
            Self::Closing => write!(f, "CLOSING"),
            Self::Closed => write!(f, "CLOSED"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct StateMachine {
    current: ConnectionState,
    transitions: u64,
    last_error: Option<WsError>,
}

impl StateMachine {
    pub fn new() -> Self {
        Self {
            current: ConnectionState::Disconnected,
            transitions: 0,
            last_error: None,
        }
    }

    pub fn current(&self) -> ConnectionState {
        self.current
    }

    pub fn transitions(&self) -> u64 {
        self.transitions
    }

    pub fn last_error(&self) -> Option<&WsError> {
        self.last_error.as_ref()
    }

    pub fn transition_to(&mut self, target: ConnectionState) -> Result<(), WsError> {
        if !self.current.can_transition_to(target) {
            let err = WsError::new(
                WsErrorCode::InvalidStateTransition,
                format!("cannot transition from {} to {}", self.current, target),
            );
            self.last_error = Some(err.clone());
            return Err(err);
        }
        self.current = target;
        self.transitions += 1;
        Ok(())
    }

    pub fn transition_to_with_error(&mut self, target: ConnectionState, error: WsError) {
        if self.current.can_transition_to(target) {
            self.current = target;
            self.transitions += 1;
            self.last_error = Some(error);
        }
    }

    pub fn reset(&mut self) {
        self.current = ConnectionState::Disconnected;
        self.transitions = 0;
        self.last_error = None;
    }
}

impl Default for StateMachine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state_is_disconnected() {
        let sm = StateMachine::new();
        assert_eq!(sm.current(), ConnectionState::Disconnected);
    }

    #[test]
    fn valid_transition_disconnected_to_connecting() {
        let mut sm = StateMachine::new();
        assert!(sm.transition_to(ConnectionState::Connecting).is_ok());
        assert_eq!(sm.current(), ConnectionState::Connecting);
        assert_eq!(sm.transitions(), 1);
    }

    #[test]
    fn invalid_transition_disconnected_to_connected() {
        let mut sm = StateMachine::new();
        let result = sm.transition_to(ConnectionState::Connected);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().code,
            WsErrorCode::InvalidStateTransition
        );
    }

    #[test]
    fn full_lifecycle_transitions() {
        let mut sm = StateMachine::new();
        assert!(sm.transition_to(ConnectionState::Connecting).is_ok());
        assert!(sm.transition_to(ConnectionState::Authenticating).is_ok());
        assert!(sm.transition_to(ConnectionState::Connected).is_ok());
        assert!(sm.transition_to(ConnectionState::Degraded).is_ok());
        assert!(sm.transition_to(ConnectionState::Reconnecting).is_ok());
        assert!(sm.transition_to(ConnectionState::Connected).is_ok());
        assert!(sm.transition_to(ConnectionState::Closing).is_ok());
        assert!(sm.transition_to(ConnectionState::Closed).is_ok());
        assert_eq!(sm.transitions(), 8);
    }

    #[test]
    fn shutdown_lifecycle() {
        let mut sm = StateMachine::new();
        assert!(sm.transition_to(ConnectionState::Connecting).is_ok());
        assert!(sm.transition_to(ConnectionState::Authenticating).is_ok());
        assert!(sm.transition_to(ConnectionState::Connected).is_ok());
        assert!(sm.transition_to(ConnectionState::Closing).is_ok());
        assert!(sm.transition_to(ConnectionState::Closed).is_ok());
    }

    #[test]
    fn degraded_can_go_reconnecting_or_disconnected() {
        let mut sm = StateMachine::new();
        sm.transition_to(ConnectionState::Connecting).unwrap();
        sm.transition_to(ConnectionState::Authenticating).unwrap();
        sm.transition_to(ConnectionState::Connected).unwrap();
        sm.transition_to(ConnectionState::Degraded).unwrap();
        assert!(sm.transition_to(ConnectionState::Reconnecting).is_ok());
    }

    #[test]
    fn terminal_state_is_closed() {
        let mut sm = StateMachine::new();
        sm.transition_to(ConnectionState::Connecting).unwrap();
        sm.transition_to(ConnectionState::Authenticating).unwrap();
        sm.transition_to(ConnectionState::Connected).unwrap();
        sm.transition_to(ConnectionState::Closing).unwrap();
        sm.transition_to(ConnectionState::Closed).unwrap();
        assert!(sm.current().is_terminal());
    }

    #[test]
    fn all_invalid_transitions_rejected() {
        let all = [
            ConnectionState::Disconnected,
            ConnectionState::Connecting,
            ConnectionState::Authenticating,
            ConnectionState::Connected,
            ConnectionState::Degraded,
            ConnectionState::Reconnecting,
            ConnectionState::Closing,
            ConnectionState::Closed,
        ];
        for from in all {
            for to in all {
                let mut sm = StateMachine::new();
                // Set initial state
                if from != ConnectionState::Disconnected {
                    // Manually set using valid sequences
                    set_state(&mut sm, from);
                }
                if from == sm.current() {
                    let result = sm.transition_to(to);
                    if from.can_transition_to(to) {
                        assert!(result.is_ok(), "expected OK: {from} -> {to}");
                    } else {
                        assert!(result.is_err(), "expected ERR: {from} -> {to}");
                    }
                }
            }
        }
    }

    fn set_state(sm: &mut StateMachine, target: ConnectionState) {
        let path = match target {
            ConnectionState::Disconnected => return,
            ConnectionState::Connecting => vec![ConnectionState::Connecting],
            ConnectionState::Authenticating => {
                vec![ConnectionState::Connecting, ConnectionState::Authenticating]
            }
            ConnectionState::Connected => {
                vec![
                    ConnectionState::Connecting,
                    ConnectionState::Authenticating,
                    ConnectionState::Connected,
                ]
            }
            ConnectionState::Degraded => {
                vec![
                    ConnectionState::Connecting,
                    ConnectionState::Authenticating,
                    ConnectionState::Connected,
                    ConnectionState::Degraded,
                ]
            }
            ConnectionState::Reconnecting => {
                vec![
                    ConnectionState::Connecting,
                    ConnectionState::Authenticating,
                    ConnectionState::Connected,
                    ConnectionState::Degraded,
                    ConnectionState::Reconnecting,
                ]
            }
            ConnectionState::Closing => {
                vec![
                    ConnectionState::Connecting,
                    ConnectionState::Authenticating,
                    ConnectionState::Connected,
                    ConnectionState::Closing,
                ]
            }
            ConnectionState::Closed => {
                vec![
                    ConnectionState::Connecting,
                    ConnectionState::Authenticating,
                    ConnectionState::Connected,
                    ConnectionState::Closing,
                    ConnectionState::Closed,
                ]
            }
        };
        for s in path {
            sm.transition_to(s).unwrap();
        }
    }

    #[test]
    fn reset_returns_to_disconnected() {
        let mut sm = StateMachine::new();
        sm.transition_to(ConnectionState::Connecting).unwrap();
        sm.transition_to(ConnectionState::Authenticating).unwrap();
        sm.reset();
        assert_eq!(sm.current(), ConnectionState::Disconnected);
        assert_eq!(sm.transitions(), 0);
    }

    #[test]
    fn is_active_states() {
        assert!(ConnectionState::Connected.is_active());
        assert!(ConnectionState::Degraded.is_active());
        assert!(!ConnectionState::Disconnected.is_active());
        assert!(!ConnectionState::Closed.is_active());
    }
}
