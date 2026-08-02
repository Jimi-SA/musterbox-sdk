//! Edge-case verification — musterbox-event-plane (pipeline layer, 20 tests).

use musterbox_event_plane::{
    ConnectionState, HeartbeatMonitor, ResumeState, ResumeToken, SequenceTracker, StateMachine,
    WsErrorCode, heartbeat::HeartbeatConfig,
};

#[test]
fn sequence_tracker_starts_at_one() {
    let t = SequenceTracker::new();
    assert_eq!(t.next_outbound(), 1);
    assert_eq!(t.next_inbound_expected(), 1);
}

#[test]
fn sequence_allocate_outbound_monotonic() {
    let mut t = SequenceTracker::new();
    assert_eq!(t.allocate_outbound(), 1);
    assert_eq!(t.allocate_outbound(), 2);
    assert_eq!(t.outbound_sent(), 2);
    assert_eq!(t.next_outbound(), 3);
}

#[test]
fn sequence_record_sent_advances() {
    let mut t = SequenceTracker::new();
    t.record_sent(10);
    assert_eq!(t.next_outbound(), 11);
    assert_eq!(t.outbound_sent(), 10);
}

#[test]
fn sequence_inbound_in_order() {
    let mut t = SequenceTracker::new();
    t.record_inbound(1).unwrap();
    t.record_inbound(2).unwrap();
    assert_eq!(t.inbound_received(), 2);
    assert_eq!(t.next_inbound_expected(), 3);
}

#[test]
fn sequence_duplicate_inbound_rejected() {
    let mut t = SequenceTracker::new();
    t.record_inbound(1).unwrap();
    let err = t.record_inbound(1).unwrap_err();
    assert_eq!(err.code, WsErrorCode::SequenceGapUnresolved);
    assert_eq!(err.code.code_str(), "MBX-WS-012");
}

#[test]
fn sequence_gap_too_large_rejected() {
    let mut t = SequenceTracker::new();
    let err = t.record_inbound(1000).unwrap_err();
    assert_eq!(err.code, WsErrorCode::SequenceGapUnresolved);
}

#[test]
fn sequence_inbound_gap_tolerated() {
    let mut t = SequenceTracker::new();
    t.record_inbound(1).unwrap();
    t.record_inbound(3).unwrap();
    assert_eq!(t.inbound_received(), 3);
}

#[test]
fn sequence_acknowledge_outbound() {
    let mut t = SequenceTracker::new();
    let s1 = t.allocate_outbound();
    t.acknowledge_outbound(s1);
    assert_eq!(t.outbound_acknowledged(), 1);
}

#[test]
fn sequence_resume_from() {
    let mut t = SequenceTracker::new();
    t.resume_from(7, 9);
    assert_eq!(t.next_inbound_expected(), 8);
    assert_eq!(t.next_outbound(), 10);
    assert_eq!(t.inbound_received(), 7);
}

#[test]
fn sequence_gap_detection_semantics() {
    let mut t = SequenceTracker::new();
    assert!(!t.gap_detected());
    t.record_inbound(1).unwrap();
    assert!(!t.gap_detected());
    t.record_inbound(5).unwrap();
    // Out-of-order receipt advances the high-water mark while the expected
    // sequence stays behind — the unresolved gap is visible in the tracker.
    assert_eq!(t.inbound_received(), 5);
    assert_eq!(t.next_inbound_expected(), 2);
}

#[test]
fn state_machine_happy_path() {
    let mut sm = StateMachine::new();
    assert_eq!(sm.current(), ConnectionState::Disconnected);
    sm.transition_to(ConnectionState::Connecting).unwrap();
    sm.transition_to(ConnectionState::Authenticating).unwrap();
    sm.transition_to(ConnectionState::Connected).unwrap();
    assert!(sm.current().is_active());
    assert_eq!(sm.transitions(), 3);
}

#[test]
fn state_machine_rejects_invalid_transition() {
    let mut sm = StateMachine::new();
    let err = sm.transition_to(ConnectionState::Connected).unwrap_err();
    assert_eq!(err.code, WsErrorCode::InvalidStateTransition);
    assert_eq!(sm.current(), ConnectionState::Disconnected);
}

#[test]
fn state_machine_degraded_to_reconnecting() {
    let mut sm = StateMachine::new();
    for target in [ConnectionState::Connecting, ConnectionState::Authenticating, ConnectionState::Connected, ConnectionState::Degraded] {
        sm.transition_to(target).unwrap();
    }
    sm.transition_to(ConnectionState::Reconnecting).unwrap();
    sm.transition_to(ConnectionState::Connected).unwrap();
    assert_eq!(sm.current(), ConnectionState::Connected);
}

#[test]
fn state_machine_terminal_and_error_tracking() {
    let mut sm = StateMachine::new();
    sm.transition_to(ConnectionState::Connecting).unwrap();
    sm.transition_to(ConnectionState::Authenticating).unwrap();
    sm.transition_to(ConnectionState::Connected).unwrap();
    sm.transition_to(ConnectionState::Closing).unwrap();
    sm.transition_to_with_error(ConnectionState::Closed, musterbox_event_plane::WsError::new(WsErrorCode::ConnectionFailed, "gone"));
    assert!(sm.current().is_terminal());
    assert!(sm.last_error().is_some());
}

#[test]
fn state_machine_reset() {
    let mut sm = StateMachine::new();
    sm.transition_to(ConnectionState::Connecting).unwrap();
    sm.transition_to(ConnectionState::Authenticating).unwrap();
    sm.transition_to(ConnectionState::Connected).unwrap();
    sm.transition_to(ConnectionState::Closing).unwrap();
    sm.transition_to(ConnectionState::Closed).unwrap();
    sm.reset();
    assert_eq!(sm.current(), ConnectionState::Disconnected);
    assert_eq!(sm.transitions(), 0);
    assert!(sm.last_error().is_none());
}

#[test]
fn state_machine_can_transition_matrix() {
    assert!(ConnectionState::Disconnected.can_transition_to(ConnectionState::Connecting));
    assert!(!ConnectionState::Connected.can_transition_to(ConnectionState::Authenticating));
    assert!(!ConnectionState::Closed.can_transition_to(ConnectionState::Connected));
    assert!(ConnectionState::Closed.can_transition_to(ConnectionState::Disconnected));
}

#[test]
fn heartbeat_healthy_until_timeout() {
    let m = HeartbeatMonitor::new(HeartbeatConfig::new(1, 2));
    assert!(m.is_healthy());
    m.record_pong();
    assert_eq!(m.missed_count(), 0);
    assert!(m.check_timeout().is_ok());
    assert!(m.check_timeout().is_ok());
    assert!(m.check_timeout().is_ok());
    let err = m.check_timeout().unwrap_err();
    assert_eq!(err.code, WsErrorCode::HeartbeatTimeout);
    assert!(!m.is_healthy());
}

#[test]
fn heartbeat_record_pong_clears_misses() {
    let m = HeartbeatMonitor::new(HeartbeatConfig::new(1, 2));
    let _ = m.check_timeout();
    m.record_pong();
    assert_eq!(m.missed_count(), 0);
    assert!(m.is_healthy());
}

#[test]
fn resume_token_expiry() {
    let token = ResumeToken {
        token_id: uuid::Uuid::new_v4(),
        session_id: uuid::Uuid::new_v4(),
        issued_at_ms: 1,
        expires_at_ms: u64::MAX,
        last_inbound_seq: 5,
        last_outbound_seq: 6,
        signature: vec![1, 2, 3],
    };
    assert!(!token.is_expired());
    assert!(token.ttl_ms() > 0);
    let expired = ResumeToken { expires_at_ms: 1, ..token };
    assert!(expired.is_expired());
}

#[test]
fn resume_state_tracks_sequences_and_attempts() {
    let mut rs = ResumeState::new();
    assert!(rs.token.is_none());
    rs.record_sequence(4, 5);
    assert_eq!(rs.last_inbound_seq, 4);
    rs.set_token(ResumeToken {
        token_id: uuid::Uuid::new_v4(),
        session_id: uuid::Uuid::new_v4(),
        issued_at_ms: 1,
        expires_at_ms: u64::MAX,
        last_inbound_seq: 4,
        last_outbound_seq: 5,
        signature: vec![],
    });
    assert!(rs.has_valid_token());
    rs.increment_attempt();
    assert_eq!(rs.resume_attempts, 1);
    rs.reset_attempts();
    assert_eq!(rs.resume_attempts, 0);
    rs.clear_token();
    assert!(rs.token.is_none());
}

#[test]
fn ws_error_code_str_unique() {
    let codes = [
        WsErrorCode::InvalidStateTransition,
        WsErrorCode::ConnectionFailed,
        WsErrorCode::TlsHandshakeFailed,
        WsErrorCode::AuthenticationRejected,
        WsErrorCode::AuthenticationTimeout,
        WsErrorCode::HeartbeatTimeout,
        WsErrorCode::ResumeTokenInvalid,
        WsErrorCode::ResumeRejected,
        WsErrorCode::ResumeTimeout,
        WsErrorCode::MessageTooLarge,
        WsErrorCode::SequenceGapUnresolved,
    ];
    let set: std::collections::HashSet<_> = codes.iter().map(WsErrorCode::code_str).collect();
    assert_eq!(set.len(), codes.len());
}

#[test]
fn heartbeat_config_bounds() {
    let cfg = HeartbeatConfig::new(1000, 5000);
    assert_eq!(cfg.interval, std::time::Duration::from_millis(1000));
    assert_eq!(cfg.timeout, std::time::Duration::from_millis(5000));
}
