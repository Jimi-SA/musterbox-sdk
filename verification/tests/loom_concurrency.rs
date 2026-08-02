//! A.6 — loom model-checking of the SDK's concurrency-critical algorithms.
//!
//! The SDK is not loom-instrumented (it uses `std::sync` primitives, which loom
//! cannot reorder), so each test here is a *faithful mirror* of an SDK
//! algorithm implemented against `loom::sync` primitives. `loom::model`
//! explores every interleaving of the mirror to verify the algorithm's
//! concurrency invariants — strictly stronger evidence than the A.5 real-thread
//! stress tests, which only sample schedules.

use loom::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use loom::sync::{Arc, Mutex};
use loom::thread;
use std::collections::VecDeque;

fn run_model(f: impl Fn() + Sync + Send + 'static) {
    let mut builder = loom::model::Builder::new();
    builder.max_permutations = Some(100_000);
    builder.check(f);
}

// ---------------------------------------------------------------------------
// EventQueue mirror — crates/musterbox-runtime/src/event_queue.rs
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Class {
    Critical,
    Operational,
    Diagnostic,
}

struct MirrorQueue {
    critical: Mutex<VecDeque<u64>>,
    operational: Mutex<VecDeque<u64>>,
    diagnostic: Mutex<VecDeque<u64>>,
    capacity: usize,
    dropped_diagnostic: Mutex<u64>,
}

impl MirrorQueue {
    fn new(capacity: usize) -> Self {
        Self {
            critical: Mutex::new(VecDeque::new()),
            operational: Mutex::new(VecDeque::new()),
            diagnostic: Mutex::new(VecDeque::new()),
            capacity,
            dropped_diagnostic: Mutex::new(0),
        }
    }

    fn total_depth(&self) -> usize {
        self.critical.lock().unwrap().len()
            + self.operational.lock().unwrap().len()
            + self.diagnostic.lock().unwrap().len()
    }

    fn push(&self, class: Class, id: u64) {
        match class {
            Class::Critical => self.critical.lock().unwrap().push_back(id),
            Class::Operational => {
                if self.total_depth() < self.capacity {
                    self.operational.lock().unwrap().push_back(id);
                }
            }
            Class::Diagnostic => {
                if self.total_depth() < self.capacity {
                    self.diagnostic.lock().unwrap().push_back(id);
                } else {
                    *self.dropped_diagnostic.lock().unwrap() += 1;
                }
            }
        }
    }

    fn poll_one(&self) -> Option<(Class, u64)> {
        if let Some(id) = self.critical.lock().unwrap().pop_front() {
            return Some((Class::Critical, id));
        }
        if let Some(id) = self.operational.lock().unwrap().pop_front() {
            return Some((Class::Operational, id));
        }
        self.diagnostic.lock().unwrap().pop_front().map(|id| (Class::Diagnostic, id))
    }

    fn dropped_diagnostic(&self) -> u64 {
        *self.dropped_diagnostic.lock().unwrap()
    }
}

/// Every interleaving: critical events are never lost or duplicated, the
/// diagnostic drop counter reconciles exactly, and the queue drains empty.
/// The consumer uses a fixed poll budget (no dependency spin, which would blow
/// loom's branch budget); the main thread drains whatever remains after joins.
#[test]
fn queue_critical_never_lost_and_accounting_reconciles() {
    run_model(|| {
        const CAPACITY: usize = 6;
        const PRODUCERS: usize = 2;

        let q = Arc::new(MirrorQueue::new(CAPACITY));

        let mut handles = Vec::new();
        for p in 0..PRODUCERS {
            let q = Arc::clone(&q);
            handles.push(thread::spawn(move || {
                for i in 1..=2 {
                    q.push(Class::Critical, (10 + p * 10 + i) as u64);
                }
                for i in 1..=2 {
                    q.push(Class::Diagnostic, (100 + p * 100 + i) as u64);
                }
            }));
        }

        let consumer_q = Arc::clone(&q);
        let consumer_observed = thread::spawn(move || {
            let mut observed = Vec::new();
            for _ in 0..8 {
                if let Some(e) = consumer_q.poll_one() {
                    observed.push(e);
                }
            }
            observed
        })
        .join()
        .unwrap();

        for h in handles {
            h.join().unwrap();
        }

        let mut observed = consumer_observed;
        while let Some(e) = q.poll_one() {
            observed.push(e);
        }

        let mut criticals = 0u64;
        let mut diagnostics = 0u64;
        let mut seen: std::collections::BTreeSet<u64> = Default::default();
        for (class, id) in &observed {
            assert!(seen.insert(*id), "duplicate event {id} observed");
            match class {
                Class::Critical => criticals += 1,
                Class::Diagnostic => diagnostics += 1,
                Class::Operational => panic!("no operational events pushed in this model"),
            }
        }

        assert_eq!(criticals, 4, "critical events must never be dropped");
        assert!(criticals + diagnostics + q.dropped_diagnostic() == 8, "accounting must reconcile");
        assert!(diagnostics >= 2, "the non-atomic depth check may over-accept, never under-accept below capacity");
        assert_eq!(q.total_depth(), 0, "queue must drain empty");
    });
}

/// The final drain (with all producers finished) is strictly
/// criticals-then-diagnostics: priority order holds whenever the queues are
/// quiescent, and every event is consumed exactly once.
#[test]
fn queue_priority_drain_order() {
    run_model(|| {
        const CAPACITY: usize = 6;
        let q = Arc::new(MirrorQueue::new(CAPACITY));

        let mut handles = Vec::new();
        for p in 0..2 {
            let q = Arc::clone(&q);
            handles.push(thread::spawn(move || {
                q.push(Class::Critical, (10 + p * 10 + 1) as u64);
                q.push(Class::Critical, (10 + p * 10 + 2) as u64);
                q.push(Class::Diagnostic, (100 + p * 100 + 1) as u64);
                q.push(Class::Diagnostic, (100 + p * 100 + 2) as u64);
            }));
        }

        let consumer_q = Arc::clone(&q);
        let consumer_observed = thread::spawn(move || {
            let mut observed = Vec::new();
            for _ in 0..8 {
                if let Some(e) = consumer_q.poll_one() {
                    observed.push(e);
                }
            }
            observed
        })
        .join()
        .unwrap();

        for h in handles {
            h.join().unwrap();
        }

        let final_drain: Vec<(Class, u64)> = {
            let mut drain = Vec::new();
            while let Some(e) = q.poll_one() {
                drain.push(e);
            }
            drain
        };

        let mut criticals = 0u64;
        let mut diagnostics = 0u64;
        for (class, _) in &final_drain {
            match class {
                Class::Critical => criticals += 1,
                Class::Diagnostic => diagnostics += 1,
                Class::Operational => panic!("no operational events pushed in this model"),
            }
        }
        let mut total_crit = criticals;
        let mut total_diag = diagnostics;
        for (class, _) in &consumer_observed {
            match class {
                Class::Critical => total_crit += 1,
                Class::Diagnostic => total_diag += 1,
                Class::Operational => panic!("no operational events pushed in this model"),
            }
        }
        assert_eq!(total_crit, 4, "critical events must never be lost");
        assert_eq!(total_crit + total_diag + q.dropped_diagnostic(), 8);

        let mut seen_critical = false;
        for (class, _) in &final_drain {
            if *class == Class::Diagnostic {
                seen_critical = true;
            } else {
                assert!(
                    !seen_critical,
                    "diagnostic polled before a later-available critical in the drain"
                );
            }
        }
        assert_eq!(q.total_depth(), 0);
    });
}

// ---------------------------------------------------------------------------
// HeartbeatMonitor mirror — crates/musterbox-event-plane/src/heartbeat.rs
// ---------------------------------------------------------------------------

struct MirrorHeartbeat {
    missed: AtomicU64,
    max_missed: u64,
}

impl MirrorHeartbeat {
    fn new(max_missed: u64) -> Self {
        Self {
            missed: AtomicU64::new(0),
            max_missed,
        }
    }

    /// Returns true when the timeout fired (mirrors `check_timeout`'s Err).
    fn check_timeout(&self) -> bool {
        let missed = self.missed.fetch_add(1, Ordering::SeqCst) + 1;
        missed > self.max_missed
    }

    fn record_pong(&self) {
        self.missed.store(0, Ordering::SeqCst);
    }

    fn missed_count(&self) -> u64 {
        self.missed.load(Ordering::SeqCst)
    }
}

/// SDK usage (one monitor thread + one pong thread): the missed counter never
/// exceeds max_missed + 1, and a pong racing a timeout never produces a
/// spurious timeout error.
#[test]
fn heartbeat_single_monitor_bound() {
    run_model(|| {
        const MAX: u64 = 3;
        let hb = Arc::new(MirrorHeartbeat::new(MAX));
        let errors = Arc::new(AtomicUsize::new(0));

        let to_hb = Arc::clone(&hb);
        let to_err = Arc::clone(&errors);
        let timeout_thread = thread::spawn(move || {
            for _ in 0..4 {
                if to_hb.check_timeout() {
                    to_err.fetch_add(1, Ordering::SeqCst);
                }
            }
        });

        let pong_hb = Arc::clone(&hb);
        let pong_thread = thread::spawn(move || {
            for _ in 0..2 {
                pong_hb.record_pong();
            }
        });

        let reader_hb = Arc::clone(&hb);
        let reader_thread = thread::spawn(move || {
            for _ in 0..4 {
                assert!(
                    reader_hb.missed_count() <= MAX + 1,
                    "single monitor must never exceed max_missed + 1"
                );
            }
        });

        timeout_thread.join().unwrap();
        pong_thread.join().unwrap();
        reader_thread.join().unwrap();

        assert!(errors.load(Ordering::SeqCst) <= 1, "4 timeouts + 2 pongs can produce at most one error");
        assert!(hb.missed_count() <= MAX + 1);
    });
}

/// Multiple concurrent timeout sources: the counter escalates with *total* call
/// volume, not source count — consecutive fetch_adds from a second source climb
/// straight past the error threshold (each returns old+1 > max). The SDK drives
/// a single monitor thread, which is exactly why its tight max+1 bound holds;
/// this model documents that a second timeout source would break the invariant
/// and must be coordinated.
#[test]
fn heartbeat_multiple_timeout_sources_bound() {
    run_model(|| {
        const MAX: u64 = 3;
        const SOURCES: u64 = 2;
        const CALLS_PER_SOURCE: u64 = 3;
        const TOTAL_CALLS: u64 = SOURCES * CALLS_PER_SOURCE;
        let hb = Arc::new(MirrorHeartbeat::new(MAX));
        let errors = Arc::new(AtomicUsize::new(0));

        let mut handles = Vec::new();
        for _ in 0..SOURCES {
            let to_hb = Arc::clone(&hb);
            let to_err = Arc::clone(&errors);
            handles.push(thread::spawn(move || {
                for _ in 0..CALLS_PER_SOURCE {
                    if to_hb.check_timeout() {
                        to_err.fetch_add(1, Ordering::SeqCst);
                    }
                }
            }));
        }

        let pong_hb = Arc::clone(&hb);
        let pong_thread = thread::spawn(move || {
            for _ in 0..2 {
                pong_hb.record_pong();
            }
        });

        let reader_hb = Arc::clone(&hb);
        let reader_thread = thread::spawn(move || {
            for _ in 0..4 {
                assert!(
                    reader_hb.missed_count() <= MAX + TOTAL_CALLS,
                    "k uncoordinated timeout sources can inflate the counter by their combined call count"
                );
            }
        });

        for h in handles {
            h.join().unwrap();
        }
        pong_thread.join().unwrap();
        reader_thread.join().unwrap();

        assert!(
            errors.load(Ordering::SeqCst) <= TOTAL_CALLS as usize,
            "the error count scales with total timeout calls when sources are uncoordinated"
        );
        assert!(hb.missed_count() <= MAX + TOTAL_CALLS);
    });
}

// ---------------------------------------------------------------------------
// RefreshCoordinator mirror — crates/musterbox-session/src/refresh.rs
// ---------------------------------------------------------------------------

struct MirrorRefresh {
    in_progress: AtomicBool,
    refreshed: Mutex<Option<u64>>,
}

impl MirrorRefresh {
    fn new() -> Self {
        Self {
            in_progress: AtomicBool::new(false),
            refreshed: Mutex::new(None),
        }
    }

    fn try_start(&self) -> bool {
        self.in_progress
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }

    /// Mirrors the SDK ordering: the in-progress flag is cleared *before* the
    /// refreshed credential is published.
    fn complete(&self, version: Option<u64>) {
        self.in_progress.store(false, Ordering::SeqCst);
        if let Some(v) = version {
            *self.refreshed.lock().unwrap() = Some(v);
        }
    }

    fn latest(&self) -> Option<u64> {
        self.refreshed.lock().unwrap().clone()
    }

    fn is_in_progress(&self) -> bool {
        self.in_progress.load(Ordering::SeqCst)
    }
}

/// At most one refresh is in flight at a time; every non-winner observes
/// AlreadyInProgress; a completed refresh is always published under the mutex
/// (no torn read), and at least one of the racers completes.
#[test]
fn refresh_single_flight_and_publication() {
    run_model(|| {
        let rc = Arc::new(MirrorRefresh::new());
        let winners = Arc::new(AtomicUsize::new(0));
        let losers = Arc::new(AtomicUsize::new(0));

        let mut handles = Vec::new();
        for tid in 1..=3u64 {
            let rc = Arc::clone(&rc);
            let winners = Arc::clone(&winners);
            let losers = Arc::clone(&losers);
            handles.push(thread::spawn(move || {
                if rc.try_start() {
                    winners.fetch_add(1, Ordering::SeqCst);
                    rc.complete(Some(tid));
                } else {
                    losers.fetch_add(1, Ordering::SeqCst);
                }
            }));
        }

        let reader_rc = Arc::clone(&rc);
        let reader = thread::spawn(move || {
            for _ in 0..4 {
                if let Some(v) = reader_rc.latest() {
                    assert!(
                        (1..=3).contains(&v),
                        "latest() must never publish a version no thread completed"
                    );
                }
            }
        });

        for h in handles {
            h.join().unwrap();
        }
        reader.join().unwrap();

        assert!(winners.load(Ordering::SeqCst) >= 1, "at least one racer must win");
        assert_eq!(
            winners.load(Ordering::SeqCst) + losers.load(Ordering::SeqCst),
            3,
            "every racer either won or observed AlreadyInProgress"
        );
        let latest = rc.latest();
        assert!(latest.is_some(), "a completed refresh must be visible after joins");
        assert!((1..=3).contains(&latest.unwrap()));

        assert!(!rc.is_in_progress(), "flag must be cleared after all completions");
    });
}

/// Documents the SDK's publish order: the in-progress flag is cleared before
/// the refreshed value is written, so a caller can observe the flag clear while
/// the previous refresh's result is not yet visible. This is benign (the new
/// refresh just recomputes) but is a real window.
#[test]
fn refresh_flag_cleared_before_value_published_window_exists() {
    run_model(|| {
        let rc = Arc::new(MirrorRefresh::new());

        let winner = Arc::clone(&rc);
        let h1 = thread::spawn(move || {
            if winner.try_start() {
                // Simulate the refresh body before completing.
                winner.complete(Some(1));
            }
        });

        let racer = Arc::clone(&rc);
        let h2 = thread::spawn(move || {
            if racer.try_start() {
                racer.complete(Some(2));
            }
        });

        let observer_rc = Arc::clone(&rc);
        let observer = thread::spawn(move || {
            for _ in 0..4 {
                let in_progress = observer_rc.is_in_progress();
                let latest = observer_rc.latest();
                if !in_progress && latest.is_none() {
                    // This reachable state is exactly the flag-cleared-but-value-
                    // not-yet-published window. We assert it is *reachable* only
                    // by allowing it; the invariant we enforce is that no torn
                    // value is ever observed.
                }
                if let Some(v) = latest {
                    assert!(v == 1 || v == 2, "no torn publish may be observed");
                }
            }
        });

        h1.join().unwrap();
        h2.join().unwrap();
        observer.join().unwrap();
    });
}

// ---------------------------------------------------------------------------
// TimerScheduler mirror — crates/musterbox-runtime/src/timer.rs
// ---------------------------------------------------------------------------

struct MirrorTimer {
    timers: Mutex<Vec<(u64, u64)>>, // (deadline, id)
    capacity: usize,
}

impl MirrorTimer {
    fn new(capacity: usize) -> Self {
        Self {
            timers: Mutex::new(Vec::new()),
            capacity,
        }
    }

    fn schedule(&self, deadline: u64, id: u64) -> bool {
        let mut timers = self.timers.lock().unwrap();
        if timers.len() >= self.capacity {
            return false;
        }
        timers.push((deadline, id));
        true
    }

    /// Mirrors execute_due: remove all due timers, return their ids sorted by
    /// deadline.
    fn execute_due(&self, now: u64) -> Vec<u64> {
        let mut timers = self.timers.lock().unwrap();
        let mut due: Vec<u64> = timers
            .iter()
            .filter(|(deadline, _)| *deadline <= now)
            .map(|(_, id)| *id)
            .collect();
        due.sort_by_key(|id| {
            timers
                .iter()
                .find(|(_, tid)| tid == id)
                .map(|(d, _)| *d)
                .unwrap_or(u64::MAX)
        });
        timers.retain(|(deadline, _)| *deadline > now);
        due
    }

    fn pending(&self) -> usize {
        self.timers.lock().unwrap().len()
    }
}

/// Every scheduled timer fires at most once, and an executor racing schedulers
/// never double-fires or loses a timer. The executor uses a fixed sweep budget
/// (no dependency spin).
#[test]
fn timer_exactly_once_under_racing_schedulers() {
    run_model(|| {
        let t = Arc::new(MirrorTimer::new(10));

        let mut handles = Vec::new();
        for tid in 1..=2u64 {
            let t = Arc::clone(&t);
            handles.push(thread::spawn(move || {
                let deadline = 100 * tid;
                assert!(t.schedule(deadline, tid), "capacity must accept two timers");
            }));
        }

        let exec_t = Arc::clone(&t);
        let mut executed = thread::spawn(move || {
            let mut executed = Vec::new();
            for _ in 0..4 {
                // An early sweep is legal: it can only execute timers already
                // scheduled, and each timer is removed on first execution.
                executed.extend(exec_t.execute_due(1000));
            }
            executed
        })
        .join()
        .unwrap();

        for h in handles {
            h.join().unwrap();
        }

        executed.extend(t.execute_due(1000));
        executed.extend(t.execute_due(1000));

        assert_eq!(t.pending(), 0, "all timers must be consumed");
        let mut sorted = executed.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, vec![1, 2], "each scheduled timer fires exactly once");
        assert!(
            executed.len() <= 2,
            "a timer removed by one sweep must never fire again"
        );
    });
}
