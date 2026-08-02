use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub struct MockWebSocketTransport {
    connected: AtomicBool,
    incoming: Arc<Mutex<Vec<Vec<u8>>>>,
    outgoing: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl MockWebSocketTransport {
    pub fn new() -> Self {
        Self {
            connected: AtomicBool::new(false),
            incoming: Arc::new(Mutex::new(Vec::new())),
            outgoing: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn connect(&self) -> Result<(), String> {
        if self.connected.load(Ordering::SeqCst) {
            return Err("already connected".into());
        }
        self.connected.store(true, Ordering::SeqCst);
        Ok(())
    }

    pub fn disconnect(&self) {
        self.connected.store(false, Ordering::SeqCst);
    }

    pub fn send(&self, message: Vec<u8>) -> Result<(), String> {
        if !self.connected.load(Ordering::SeqCst) {
            return Err("not connected".into());
        }
        self.outgoing.lock().unwrap().push(message);
        Ok(())
    }

    pub fn receive(&self) -> Result<Option<Vec<u8>>, String> {
        if !self.connected.load(Ordering::SeqCst) {
            return Err("not connected".into());
        }
        let mut incoming = self.incoming.lock().unwrap();
        if incoming.is_empty() {
            return Ok(None);
        }
        Ok(Some(incoming.remove(0)))
    }

    pub fn inject_incoming(&self, message: Vec<u8>) {
        self.incoming.lock().unwrap().push(message);
    }

    pub fn queue_outgoing(&self, count: usize) -> Vec<Vec<u8>> {
        let outgoing = self.outgoing.lock().unwrap();
        outgoing.iter().take(count).cloned().collect()
    }

    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
    }

    pub fn clear(&self) {
        self.incoming.lock().unwrap().clear();
        self.outgoing.lock().unwrap().clear();
        self.connected.store(false, Ordering::SeqCst);
    }

    pub fn sent_messages(&self) -> Vec<Vec<u8>> {
        self.outgoing.lock().unwrap().clone()
    }

    pub fn assert_sent_count(&self, expected: usize) {
        let count = self.sent_messages().len();
        assert_eq!(
            count, expected,
            "expected {expected} sent messages, got {count}"
        );
    }

    pub fn assert_sent_contains(&self, substring: &str) {
        let sent = self.sent_messages();
        let found = sent.iter().any(|m| {
            std::str::from_utf8(m)
                .ok()
                .is_some_and(|s| s.contains(substring))
        });
        assert!(
            found,
            "expected a sent message containing '{substring}', not found in {count} messages",
            count = sent.len()
        );
    }
}

impl Default for MockWebSocketTransport {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_transport_is_disconnected() {
        let ws = MockWebSocketTransport::new();
        assert!(!ws.is_connected());
    }

    #[test]
    fn connect_sets_connected_state() {
        let ws = MockWebSocketTransport::new();
        ws.connect().unwrap();
        assert!(ws.is_connected());
    }

    #[test]
    fn disconnect_clears_connected_state() {
        let ws = MockWebSocketTransport::new();
        ws.connect().unwrap();
        ws.disconnect();
        assert!(!ws.is_connected());
    }

    #[test]
    fn double_connect_returns_error() {
        let ws = MockWebSocketTransport::new();
        ws.connect().unwrap();
        let err = ws.connect().unwrap_err();
        assert!(err.contains("already connected"));
    }

    #[test]
    fn send_fails_when_disconnected() {
        let ws = MockWebSocketTransport::new();
        let err = ws.send(b"hello".to_vec()).unwrap_err();
        assert!(err.contains("not connected"));
    }

    #[test]
    fn send_records_outgoing_message() {
        let ws = MockWebSocketTransport::new();
        ws.connect().unwrap();
        ws.send(b"message1".to_vec()).unwrap();
        ws.send(b"message2".to_vec()).unwrap();
        ws.assert_sent_count(2);
    }

    #[test]
    fn receive_fails_when_disconnected() {
        let ws = MockWebSocketTransport::new();
        let err = ws.receive().unwrap_err();
        assert!(err.contains("not connected"));
    }

    #[test]
    fn receive_returns_injected_messages() {
        let ws = MockWebSocketTransport::new();
        ws.connect().unwrap();
        ws.inject_incoming(b"incoming1".to_vec());
        ws.inject_incoming(b"incoming2".to_vec());

        let msg1 = ws.receive().unwrap().expect("should have message");
        assert_eq!(msg1, b"incoming1");

        let msg2 = ws.receive().unwrap().expect("should have message");
        assert_eq!(msg2, b"incoming2");
    }

    #[test]
    fn receive_returns_none_when_no_injected_messages() {
        let ws = MockWebSocketTransport::new();
        ws.connect().unwrap();
        let result = ws.receive().unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn inject_incoming_queues_message() {
        let ws = MockWebSocketTransport::new();
        ws.connect().unwrap();
        ws.inject_incoming(b"queued".to_vec());
        let msg = ws.receive().unwrap().expect("should have message");
        assert_eq!(msg, b"queued");
    }

    #[test]
    fn queue_outgoing_returns_requested_count() {
        let ws = MockWebSocketTransport::new();
        ws.connect().unwrap();
        ws.send(b"a".to_vec()).unwrap();
        ws.send(b"b".to_vec()).unwrap();
        ws.send(b"c".to_vec()).unwrap();

        let msgs = ws.queue_outgoing(2);
        assert_eq!(msgs.len(), 2);
    }

    #[test]
    fn clear_resets_all_state() {
        let ws = MockWebSocketTransport::new();
        ws.connect().unwrap();
        ws.send(b"data".to_vec()).unwrap();
        ws.inject_incoming(b"incoming".to_vec());
        ws.clear();

        assert!(!ws.is_connected());
        ws.connect().unwrap();
        assert!(ws.receive().unwrap().is_none());
        assert_eq!(ws.sent_messages().len(), 0);
    }

    #[test]
    fn sent_messages_returns_all_outgoing() {
        let ws = MockWebSocketTransport::new();
        ws.connect().unwrap();
        ws.send(b"msg1".to_vec()).unwrap();
        ws.send(b"msg2".to_vec()).unwrap();

        let sent = ws.sent_messages();
        assert_eq!(sent.len(), 2);
        assert_eq!(sent[0], b"msg1");
        assert_eq!(sent[1], b"msg2");
    }

    #[test]
    fn assert_sent_contains_checks_content() {
        let ws = MockWebSocketTransport::new();
        ws.connect().unwrap();
        ws.send(br#"{"type":"test"}"#.to_vec()).unwrap();
        ws.assert_sent_contains("test");
    }

    #[test]
    #[should_panic(expected = "expected")]
    fn assert_sent_count_panics_on_mismatch() {
        let ws = MockWebSocketTransport::new();
        ws.connect().unwrap();
        ws.send(b"msg".to_vec()).unwrap();
        ws.assert_sent_count(5);
    }
}
