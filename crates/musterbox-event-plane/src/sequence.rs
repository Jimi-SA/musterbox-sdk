use serde::{Deserialize, Serialize};

use crate::error::{WsError, WsErrorCode};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SequenceTracker {
    inbound_next: u64,
    inbound_received: u64,
    outbound_next: u64,
    outbound_sent: u64,
    outbound_acknowledged: u64,
    gap_window_size: u32,
}

impl SequenceTracker {
    pub fn new() -> Self {
        Self {
            inbound_next: 1,
            inbound_received: 0,
            outbound_next: 1,
            outbound_sent: 0,
            outbound_acknowledged: 0,
            gap_window_size: 100,
        }
    }

    pub fn with_initial_outbound(initial: u64) -> Self {
        Self {
            inbound_next: 1,
            inbound_received: 0,
            outbound_next: initial,
            outbound_sent: initial.saturating_sub(1),
            outbound_acknowledged: initial.saturating_sub(1),
            gap_window_size: 100,
        }
    }

    pub fn next_inbound_expected(&self) -> u64 {
        self.inbound_next
    }

    pub fn next_outbound(&self) -> u64 {
        self.outbound_next
    }

    pub fn inbound_received(&self) -> u64 {
        self.inbound_received
    }

    pub fn outbound_sent(&self) -> u64 {
        self.outbound_sent
    }

    pub fn outbound_acknowledged(&self) -> u64 {
        self.outbound_acknowledged
    }

    pub fn allocate_outbound(&mut self) -> u64 {
        let seq = self.outbound_next;
        self.outbound_next += 1;
        self.outbound_sent = seq;
        seq
    }

    pub fn record_sent(&mut self, seq: u64) {
        if seq > self.outbound_sent {
            self.outbound_sent = seq;
        }
        if seq >= self.outbound_next {
            self.outbound_next = seq + 1;
        }
    }

    pub fn record_inbound(&mut self, seq: u64) -> Result<(), WsError> {
        if seq <= self.inbound_received {
            return Err(WsError::new(
                WsErrorCode::SequenceGapUnresolved,
                format!(
                    "duplicate or old sequence: got {seq}, last received {}",
                    self.inbound_received
                ),
            ));
        }

        if seq == self.inbound_next {
            self.inbound_next += 1;
            self.inbound_received = seq;
        } else if seq > self.inbound_next {
            let gap = seq - self.inbound_next;
            if gap > u64::from(self.gap_window_size) {
                return Err(WsError::new(
                    WsErrorCode::SequenceGapUnresolved,
                    format!(
                        "sequence gap too large: expected {}, got {} (gap: {})",
                        self.inbound_next, seq, gap
                    ),
                ));
            }
            self.inbound_received = seq;
        }

        Ok(())
    }

    pub fn acknowledge_outbound(&mut self, seq: u64) {
        if seq > self.outbound_acknowledged {
            self.outbound_acknowledged = seq;
        }
    }

    pub fn resume_from(&mut self, inbound_seq: u64, outbound_seq: u64) {
        self.inbound_next = inbound_seq + 1;
        self.inbound_received = inbound_seq;
        if outbound_seq > self.outbound_next {
            self.outbound_next = outbound_seq + 1;
            self.outbound_sent = outbound_seq;
        }
    }

    pub fn gap_detected(&self) -> bool {
        self.inbound_received > 0 && self.inbound_received < self.inbound_next - 1
    }
}

impl Default for SequenceTracker {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_sequence_numbers() {
        let st = SequenceTracker::new();
        assert_eq!(st.next_inbound_expected(), 1);
        assert_eq!(st.next_outbound(), 1);
        assert_eq!(st.inbound_received(), 0);
    }

    #[test]
    fn allocate_outbound_increments() {
        let mut st = SequenceTracker::new();
        assert_eq!(st.allocate_outbound(), 1);
        assert_eq!(st.allocate_outbound(), 2);
        assert_eq!(st.allocate_outbound(), 3);
    }

    #[test]
    fn record_inbound_in_order() {
        let mut st = SequenceTracker::new();
        st.record_inbound(1).unwrap();
        assert_eq!(st.next_inbound_expected(), 2);
        st.record_inbound(2).unwrap();
        assert_eq!(st.next_inbound_expected(), 3);
    }

    #[test]
    fn record_inbound_out_of_order() {
        let mut st = SequenceTracker::new();
        st.record_inbound(2).unwrap();
        assert_eq!(st.inbound_received(), 2);
    }

    #[test]
    fn duplicate_inbound_rejected() {
        let mut st = SequenceTracker::new();
        st.record_inbound(1).unwrap();
        let result = st.record_inbound(1);
        assert!(result.is_err());
    }

    #[test]
    fn gap_too_large_rejected() {
        let mut st = SequenceTracker::new();
        let result = st.record_inbound(200);
        assert!(result.is_err());
    }

    #[test]
    fn acknowledge_outbound() {
        let mut st = SequenceTracker::new();
        st.acknowledge_outbound(5);
        assert_eq!(st.outbound_acknowledged(), 5);
    }

    #[test]
    fn resume_from_recovery() {
        let mut st = SequenceTracker::new();
        st.resume_from(42, 37);
        assert_eq!(st.next_inbound_expected(), 43);
        assert_eq!(st.inbound_received(), 42);
        assert!(st.outbound_next > 37);
    }

    #[test]
    fn monotonic_outbound() {
        let mut st = SequenceTracker::new();
        let mut last = 0u64;
        for _ in 0..100 {
            let seq = st.allocate_outbound();
            assert!(seq > last);
            last = seq;
        }
    }
}
