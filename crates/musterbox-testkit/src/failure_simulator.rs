use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub enum FailureCondition {
    Always,
    AfterN(usize),
    EveryNth(usize),
    Random(f64),
    ByUrlContains(String),
}

#[derive(Debug, Clone)]
pub enum FailureAction {
    Timeout,
    Disconnect,
    CorruptData,
    StatusCode(u16),
    Delay(u64),
    NetworkError,
}

#[derive(Debug, Clone)]
pub struct FailureRule {
    pub condition: FailureCondition,
    pub action: FailureAction,
}

pub struct FailureSimulator {
    rules: Arc<Mutex<Vec<FailureRule>>>,
    call_counter: AtomicUsize,
    failure_counter: AtomicUsize,
}

impl FailureSimulator {
    pub fn new() -> Self {
        Self {
            rules: Arc::new(Mutex::new(Vec::new())),
            call_counter: AtomicUsize::new(0),
            failure_counter: AtomicUsize::new(0),
        }
    }

    pub fn add_rule(&self, condition: FailureCondition, action: FailureAction) {
        self.rules
            .lock()
            .unwrap()
            .push(FailureRule { condition, action });
    }

    pub fn clear_rules(&self) {
        self.rules.lock().unwrap().clear();
    }

    pub fn check(&self, context: &str) -> Option<FailureAction> {
        let call = self.call_counter.fetch_add(1, Ordering::SeqCst);
        let rules = self.rules.lock().unwrap();

        for rule in rules.iter() {
            let should_fail = match &rule.condition {
                FailureCondition::Always => true,
                FailureCondition::AfterN(n) => call >= *n,
                FailureCondition::EveryNth(n) if *n > 0 => call > 0 && call % n == 0,
                FailureCondition::EveryNth(_) => false,
                FailureCondition::Random(prob) => {
                    let r: f64 = rand::random();
                    r < *prob
                }
                FailureCondition::ByUrlContains(pattern) => context.contains(pattern),
            };

            if should_fail {
                self.failure_counter.fetch_add(1, Ordering::SeqCst);
                return Some(rule.action.clone());
            }
        }

        None
    }

    pub fn call_count(&self) -> usize {
        self.call_counter.load(Ordering::SeqCst)
    }

    pub fn failure_count(&self) -> usize {
        self.failure_counter.load(Ordering::SeqCst)
    }

    pub fn reset_counts(&self) {
        self.call_counter.store(0, Ordering::SeqCst);
        self.failure_counter.store(0, Ordering::SeqCst);
    }
}

impl Default for FailureSimulator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_simulator_has_zero_counts() {
        let sim = FailureSimulator::new();
        assert_eq!(sim.call_count(), 0);
        assert_eq!(sim.failure_count(), 0);
    }

    #[test]
    fn check_with_no_rules_returns_none() {
        let sim = FailureSimulator::new();
        assert!(sim.check("any").is_none());
        assert_eq!(sim.call_count(), 1);
    }

    #[test]
    fn always_condition_always_fails() {
        let sim = FailureSimulator::new();
        sim.add_rule(FailureCondition::Always, FailureAction::Timeout);

        assert!(sim.check("anything").is_some());
        assert!(sim.check("else").is_some());
        assert_eq!(sim.failure_count(), 2);
    }

    #[test]
    fn after_n_condition() {
        let sim = FailureSimulator::new();
        sim.add_rule(FailureCondition::AfterN(3), FailureAction::Disconnect);

        assert!(sim.check("ok").is_none());
        assert!(sim.check("ok").is_none());
        assert!(sim.check("ok").is_none());
        assert!(sim.check("fail").is_some());
        assert_eq!(sim.failure_count(), 1);
    }

    #[test]
    fn every_nth_condition() {
        let sim = FailureSimulator::new();
        sim.add_rule(FailureCondition::EveryNth(2), FailureAction::Delay(100));

        assert!(sim.check("1").is_none());
        assert!(sim.check("2").is_none());
        assert!(sim.check("3").is_some());
        assert!(sim.check("4").is_none());
        assert!(sim.check("5").is_some());
        assert_eq!(sim.failure_count(), 2);
    }

    #[test]
    fn by_url_contains_condition() {
        let sim = FailureSimulator::new();
        sim.add_rule(
            FailureCondition::ByUrlContains("/fail".into()),
            FailureAction::StatusCode(500),
        );

        assert!(sim.check("/ok/path").is_none());
        let action = sim.check("/fail/path");
        assert!(action.is_some());
        assert!(matches!(action.unwrap(), FailureAction::StatusCode(500)));
        assert_eq!(sim.failure_count(), 1);
    }

    #[test]
    fn clear_rules_removes_all() {
        let sim = FailureSimulator::new();
        sim.add_rule(FailureCondition::Always, FailureAction::Timeout);
        sim.clear_rules();
        assert!(sim.check("any").is_none());
    }

    #[test]
    fn reset_counts_clears_counters() {
        let sim = FailureSimulator::new();
        sim.add_rule(FailureCondition::Always, FailureAction::Timeout);
        sim.check("x");
        sim.check("y");
        assert_eq!(sim.call_count(), 2);
        assert_eq!(sim.failure_count(), 2);

        sim.reset_counts();
        assert_eq!(sim.call_count(), 0);
        assert_eq!(sim.failure_count(), 0);
    }

    #[test]
    fn multiple_rules_first_match_wins() {
        let sim = FailureSimulator::new();
        sim.add_rule(
            FailureCondition::ByUrlContains("/timeout".into()),
            FailureAction::Timeout,
        );
        sim.add_rule(
            FailureCondition::ByUrlContains("/error".into()),
            FailureAction::StatusCode(500),
        );

        let action = sim.check("/timeout/path");
        assert!(matches!(action, Some(FailureAction::Timeout)));

        let action = sim.check("/error/path");
        assert!(matches!(action, Some(FailureAction::StatusCode(500))));
    }

    #[test]
    fn random_condition_probability_zero_never_fails() {
        let sim = FailureSimulator::new();
        sim.add_rule(FailureCondition::Random(0.0), FailureAction::Timeout);

        for _ in 0..100 {
            assert!(sim.check("x").is_none());
        }
        assert_eq!(sim.failure_count(), 0);
    }

    #[test]
    fn status_code_action_preserves_code() {
        let sim = FailureSimulator::new();
        sim.add_rule(FailureCondition::Always, FailureAction::StatusCode(429));

        let action = sim.check("any").unwrap();
        match action {
            FailureAction::StatusCode(code) => assert_eq!(code, 429),
            _ => panic!("expected StatusCode"),
        }
    }

    #[test]
    fn delay_action_preserves_duration() {
        let sim = FailureSimulator::new();
        sim.add_rule(FailureCondition::Always, FailureAction::Delay(5000));

        let action = sim.check("any").unwrap();
        match action {
            FailureAction::Delay(ms) => assert_eq!(ms, 5000),
            _ => panic!("expected Delay"),
        }
    }

    #[test]
    fn failure_action_debug() {
        let actions = [
            FailureAction::Timeout,
            FailureAction::Disconnect,
            FailureAction::CorruptData,
            FailureAction::StatusCode(403),
            FailureAction::Delay(100),
            FailureAction::NetworkError,
        ];
        for action in &actions {
            let debug = format!("{action:?}");
            assert!(!debug.is_empty());
        }
    }

    #[test]
    fn failure_condition_debug() {
        let conditions = [
            FailureCondition::Always,
            FailureCondition::AfterN(5),
            FailureCondition::EveryNth(3),
            FailureCondition::Random(0.5),
            FailureCondition::ByUrlContains("test".into()),
        ];
        for condition in &conditions {
            let debug = format!("{condition:?}");
            assert!(!debug.is_empty());
        }
    }

    #[test]
    fn call_count_tracks_checks() {
        let sim = FailureSimulator::new();
        assert_eq!(sim.call_count(), 0);
        let _ = sim.check("a");
        assert_eq!(sim.call_count(), 1);
        let _ = sim.check("b");
        assert_eq!(sim.call_count(), 2);
    }
}
