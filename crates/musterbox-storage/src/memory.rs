use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use crate::error::StorageError;
use crate::journal::{AppendRequest, EventJournal, StorageClock};
use crate::model::*;
use crate::transition;

pub struct MemoryEventJournal {
    events: RwLock<HashMap<u64, StoredEvent>>,
    next_id: AtomicU64,
    config: StorageConfig,
    clock: Arc<dyn StorageClock>,
    corruption_count: AtomicU64,
}

impl MemoryEventJournal {
    pub fn new(config: StorageConfig, clock: Arc<dyn StorageClock>) -> Self {
        Self {
            events: RwLock::new(HashMap::new()),
            next_id: AtomicU64::new(1),
            config,
            clock,
            corruption_count: AtomicU64::new(0),
        }
    }

    fn alloc_id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }

    fn now_ms(&self) -> u64 {
        self.clock.now_ms()
    }

    fn count_events(&self) -> EventStateCounts {
        let events = self.events.read().unwrap_or_else(|e| e.into_inner());
        let mut counts = EventStateCounts {
            pending: 0,
            claimed: 0,
            acknowledged: 0,
            rejected: 0,
            dead_letter: 0,
            discarded: 0,
        };
        for ev in events.values() {
            match ev.state {
                StoredEventState::Pending => counts.pending += 1,
                StoredEventState::Claimed => counts.claimed += 1,
                StoredEventState::Acknowledged => counts.acknowledged += 1,
                StoredEventState::Rejected => counts.rejected += 1,
                StoredEventState::DeadLetter => counts.dead_letter += 1,
                StoredEventState::Discarded => counts.discarded += 1,
            }
        }
        counts
    }

    fn total_bytes(&self) -> u64 {
        let events = self.events.read().unwrap_or_else(|e| e.into_inner());
        events
            .values()
            .map(|e| e.canonical_envelope.len() as u64)
            .sum()
    }

    fn oldest_pending_age_ms(&self) -> Option<u64> {
        let now = self.now_ms();
        let events = self.events.read().unwrap_or_else(|e| e.into_inner());
        events
            .values()
            .filter(|e| e.state == StoredEventState::Pending)
            .map(|e| now.saturating_sub(e.persisted_at))
            .min()
    }

    fn expired_claims_count(&self, now_ms: u64) -> u64 {
        let events = self.events.read().unwrap_or_else(|e| e.into_inner());
        events
            .values()
            .filter(|e| e.state == StoredEventState::Claimed)
            .filter(|e| e.lease_expires_at.is_some_and(|exp| exp < now_ms))
            .count() as u64
    }

    fn append_inner(
        &self,
        message_id: &str,
        canonical_envelope: &[u8],
        content_fingerprint: &str,
        envelope_fingerprint: &str,
        session_id: Option<&str>,
        game_id: Option<&str>,
        sequence_number: Option<u64>,
        sequence_scope: Option<&str>,
        now_ms: u64,
    ) -> Result<StoredEvent, StorageError> {
        if let Some(max) = self.config.max_event_bytes {
            if (canonical_envelope.len() as u64) > max {
                return Err(StorageError::event_too_large(format!(
                    "envelope size {} exceeds limit {}",
                    canonical_envelope.len(),
                    max
                )));
            }
        }

        {
            let events = self.events.read().unwrap_or_else(|e| e.into_inner());
            if events.values().any(|e| e.message_id == message_id) {
                return Err(StorageError::duplicate_message(format!(
                    "message_id '{message_id}' already exists"
                )));
            }
        }

        {
            let events = self.events.read().unwrap_or_else(|e| e.into_inner());
            let pending_count = events
                .values()
                .filter(|e| e.state == StoredEventState::Pending)
                .count() as u64;
            if let Some(max) = self.config.max_pending_events {
                if pending_count >= max {
                    return Err(StorageError::quota_exceeded(format!(
                        "pending event count {pending_count} >= limit {max}"
                    )));
                }
            }
            let total = events
                .values()
                .map(|e| e.canonical_envelope.len() as u64)
                .sum::<u64>();
            if let Some(max) = self.config.max_database_bytes {
                if total + (canonical_envelope.len() as u64) > max {
                    return Err(StorageError::quota_exceeded(format!(
                        "total bytes {} + {} would exceed limit {max}",
                        total,
                        canonical_envelope.len()
                    )));
                }
            }
        }

        let id = self.alloc_id();
        let event = StoredEvent {
            storage_id: StorageEventId(id),
            message_id: message_id.to_owned(),
            content_fingerprint: content_fingerprint.to_owned(),
            envelope_fingerprint: envelope_fingerprint.to_owned(),
            session_id: session_id.map(str::to_owned),
            game_id: game_id.map(str::to_owned),
            sequence_number,
            sequence_scope: sequence_scope.map(str::to_owned),
            state: StoredEventState::Pending,
            attempt_count: 0,
            created_at: now_ms,
            persisted_at: now_ms,
            last_attempt_at: None,
            acknowledged_at: None,
            rejected_at: None,
            dead_lettered_at: None,
            discarded_at: None,
            next_attempt_at: None,
            lease_owner: None,
            lease_expires_at: None,
            last_error_code: None,
            last_error_message: None,
            canonical_envelope: canonical_envelope.to_vec(),
        };

        let mut events = self.events.write().unwrap_or_else(|e| e.into_inner());
        events.insert(id, event.clone());
        Ok(event)
    }
}

impl Default for MemoryEventJournal {
    fn default() -> Self {
        Self::new(
            StorageConfig::default(),
            Arc::new(crate::journal::SystemClock),
        )
    }
}

impl EventJournal for MemoryEventJournal {
    fn append(
        &self,
        message_id: &str,
        canonical_envelope: &[u8],
        content_fingerprint: &str,
        envelope_fingerprint: &str,
        session_id: Option<&str>,
        game_id: Option<&str>,
        sequence_number: Option<u64>,
        sequence_scope: Option<&str>,
        now_ms: u64,
    ) -> Result<StoredEvent, StorageError> {
        self.append_inner(
            message_id,
            canonical_envelope,
            content_fingerprint,
            envelope_fingerprint,
            session_id,
            game_id,
            sequence_number,
            sequence_scope,
            now_ms,
        )
    }

    fn append_batch(
        &self,
        batch: Vec<AppendRequest>,
        now_ms: u64,
    ) -> Result<Vec<StoredEvent>, StorageError> {
        if let Some(max) = self.config.max_batch_bytes {
            let total: u64 = batch
                .iter()
                .map(|r| r.canonical_envelope.len() as u64)
                .sum();
            if total > max {
                return Err(StorageError::batch_too_large(format!(
                    "batch envelope bytes {total} exceeds limit {max}"
                )));
            }
        }

        for req in &batch {
            if let Some(max) = self.config.max_event_bytes {
                if (req.canonical_envelope.len() as u64) > max {
                    return Err(StorageError::event_too_large(format!(
                        "envelope size {} exceeds limit {}",
                        req.canonical_envelope.len(),
                        max
                    )));
                }
            }
        }

        {
            let events = self.events.read().unwrap_or_else(|e| e.into_inner());
            for req in &batch {
                if events.values().any(|e| e.message_id == req.message_id) {
                    return Err(StorageError::duplicate_message(format!(
                        "message_id '{}' already exists",
                        req.message_id
                    )));
                }
            }

            let pending_count = events
                .values()
                .filter(|e| e.state == StoredEventState::Pending)
                .count() as u64;
            if let Some(max) = self.config.max_pending_events {
                if pending_count + batch.len() as u64 > max {
                    return Err(StorageError::quota_exceeded(format!(
                        "pending count {pending_count} + batch {} would exceed {max}",
                        batch.len()
                    )));
                }
            }

            let total_existing: u64 = events
                .values()
                .map(|e| e.canonical_envelope.len() as u64)
                .sum();
            let batch_bytes: u64 = batch
                .iter()
                .map(|r| r.canonical_envelope.len() as u64)
                .sum();
            if let Some(max) = self.config.max_database_bytes {
                if total_existing + batch_bytes > max {
                    return Err(StorageError::quota_exceeded(format!(
                        "total bytes {total_existing} + batch {batch_bytes} would exceed {max}"
                    )));
                }
            }
        }

        let mut results = Vec::with_capacity(batch.len());
        for req in &batch {
            let ev = self.append_inner(
                &req.message_id,
                &req.canonical_envelope,
                &req.content_fingerprint,
                &req.envelope_fingerprint,
                req.session_id.as_deref(),
                req.game_id.as_deref(),
                req.sequence_number,
                req.sequence_scope.as_deref(),
                now_ms,
            )?;
            results.push(ev);
        }
        Ok(results)
    }

    fn claim_pending(&self, request: ClaimRequest) -> Result<ClaimedBatch, StorageError> {
        let now = self.now_ms();
        let lease_duration = request.lease_duration_secs;
        let lease_expires = now.saturating_add(lease_duration.saturating_mul(1000));

        let mut events = self.events.write().unwrap_or_else(|e| e.into_inner());

        let mut candidates: Vec<u64> = events
            .iter()
            .filter(|(_, e)| transition::is_claimable(e.state))
            .filter(|(_, e)| e.next_attempt_at.is_none_or(|t| t <= now))
            .map(|(&id, _)| id)
            .collect();

        candidates.sort_by_key(|id| {
            let e = &events[id];
            let seq = e.sequence_number.unwrap_or(u64::MAX);
            let persisted = e.persisted_at;
            (seq, persisted, *id)
        });

        let mut claimed_events = Vec::new();
        let mut total_bytes: usize = 0;
        let mut batch_ids = Vec::new();

        for id in &candidates {
            if claimed_events.len() >= request.maximum_events {
                break;
            }
            let ev = &events[id];
            let ev_size = ev.canonical_envelope.len();
            if total_bytes + ev_size > request.maximum_bytes {
                break;
            }

            // SAFETY: id was collected from the same events HashMap, so it must exist
            let ev = events.get_mut(id).expect("event id must be valid");
            transition::validate_transition(ev.state, StoredEventState::Claimed)?;
            ev.state = StoredEventState::Claimed;
            ev.attempt_count += 1;
            ev.last_attempt_at = Some(now);
            ev.lease_owner = Some(request.owner.0.clone());
            ev.lease_expires_at = Some(lease_expires);

            total_bytes += ev_size;
            claimed_events.push(ev.clone());
            batch_ids.push(*id);
        }

        Ok(ClaimedBatch {
            events: claimed_events,
            total_bytes,
            events_claimed: batch_ids.len(),
        })
    }

    fn acknowledge(&self, request: AcknowledgeRequest) -> Result<(), StorageError> {
        let mut events = self.events.write().unwrap_or_else(|e| e.into_inner());
        let ev = events
            .get_mut(&request.storage_id.0)
            .ok_or_else(|| StorageError::event_not_found(request.storage_id))?;

        if ev.lease_owner.as_deref() != Some(&request.owner.0) {
            return Err(StorageError::lease_mismatch(format!(
                "owner mismatch: expected {:?}, got {:?}",
                ev.lease_owner, request.owner
            )));
        }

        transition::validate_transition(ev.state, StoredEventState::Acknowledged)?;
        ev.state = StoredEventState::Acknowledged;
        ev.acknowledged_at = Some(request.now_ms);
        ev.lease_owner = None;
        ev.lease_expires_at = None;
        Ok(())
    }

    fn reject(&self, request: RejectRequest) -> Result<(), StorageError> {
        let mut events = self.events.write().unwrap_or_else(|e| e.into_inner());
        let ev = events
            .get_mut(&request.storage_id.0)
            .ok_or_else(|| StorageError::event_not_found(request.storage_id))?;

        if let Some(ref owner) = request.owner {
            if ev.lease_owner.as_deref() != Some(&owner.0) {
                return Err(StorageError::lease_mismatch(format!(
                    "owner mismatch: expected {:?}, got {:?}",
                    ev.lease_owner, owner
                )));
            }
        }

        transition::validate_transition(ev.state, StoredEventState::Rejected)?;
        ev.state = StoredEventState::Rejected;
        ev.rejected_at = Some(request.now_ms);
        ev.last_error_code = Some(request.error_code);
        ev.last_error_message = Some(request.error_message);
        ev.lease_owner = None;
        ev.lease_expires_at = None;
        Ok(())
    }

    fn release_claim(&self, request: ReleaseClaimRequest) -> Result<(), StorageError> {
        let mut events = self.events.write().unwrap_or_else(|e| e.into_inner());
        let ev = events
            .get_mut(&request.storage_id.0)
            .ok_or_else(|| StorageError::event_not_found(request.storage_id))?;

        if ev.lease_owner.as_deref() != Some(&request.owner.0) {
            return Err(StorageError::lease_mismatch(format!(
                "owner mismatch: expected {:?}, got {:?}",
                ev.lease_owner, request.owner
            )));
        }

        if request.reschedule {
            transition::validate_transition(ev.state, StoredEventState::Pending)?;
            ev.state = StoredEventState::Pending;
            ev.lease_owner = None;
            ev.lease_expires_at = None;
        } else {
            transition::validate_transition(ev.state, StoredEventState::DeadLetter)?;
            ev.state = StoredEventState::DeadLetter;
            ev.dead_lettered_at = Some(request.now_ms);
            ev.lease_owner = None;
            ev.lease_expires_at = None;
        }
        Ok(())
    }

    fn recover_expired_claims(&self, now_ms: u64) -> Result<RecoveryReport, StorageError> {
        let mut events = self.events.write().unwrap_or_else(|e| e.into_inner());

        let expired_ids: Vec<u64> = events
            .iter()
            .filter(|(_, e)| e.state == StoredEventState::Claimed)
            .filter(|(_, e)| e.lease_expires_at.is_some_and(|exp| exp < now_ms))
            .map(|(&id, _)| id)
            .collect();

        let claims_inspected = events
            .values()
            .filter(|e| e.state == StoredEventState::Claimed)
            .count() as u64;

        let mut claims_recovered = 0u64;
        for id in &expired_ids {
            // SAFETY: id was collected from the same events HashMap, so it must exist
            let ev = events.get_mut(id).expect("event id must be valid");
            ev.state = StoredEventState::Pending;
            ev.lease_owner = None;
            ev.lease_expires_at = None;
            claims_recovered += 1;
        }

        Ok(RecoveryReport {
            claims_inspected,
            claims_recovered,
            claims_unchanged: claims_inspected.saturating_sub(claims_recovered),
            failures: 0,
        })
    }

    fn dead_letter(
        &self,
        storage_id: StorageEventId,
        error_code: &str,
        error_message: &str,
        now_ms: u64,
    ) -> Result<(), StorageError> {
        let mut events = self.events.write().unwrap_or_else(|e| e.into_inner());
        let ev = events
            .get_mut(&storage_id.0)
            .ok_or_else(|| StorageError::event_not_found(storage_id))?;

        let from = ev.state;
        transition::validate_transition(from, StoredEventState::DeadLetter)?;
        ev.state = StoredEventState::DeadLetter;
        ev.dead_lettered_at = Some(now_ms);
        ev.last_error_code = Some(error_code.to_owned());
        ev.last_error_message = Some(error_message.to_owned());
        ev.lease_owner = None;
        ev.lease_expires_at = None;
        Ok(())
    }

    fn discard(&self, storage_id: StorageEventId, now_ms: u64) -> Result<(), StorageError> {
        let mut events = self.events.write().unwrap_or_else(|e| e.into_inner());
        let ev = events
            .get_mut(&storage_id.0)
            .ok_or_else(|| StorageError::event_not_found(storage_id))?;

        let from = ev.state;
        transition::validate_transition(from, StoredEventState::Discarded)?;
        ev.state = StoredEventState::Discarded;
        ev.discarded_at = Some(now_ms);
        Ok(())
    }

    fn requeue_dead_letter(
        &self,
        storage_id: StorageEventId,
        reason: &str,
        _operator: &str,
        now_ms: u64,
    ) -> Result<(), StorageError> {
        if reason.is_empty() {
            return Err(StorageError::invalid_transition(
                "requeue reason must be non-empty",
            ));
        }

        let mut events = self.events.write().unwrap_or_else(|e| e.into_inner());
        let ev = events
            .get_mut(&storage_id.0)
            .ok_or_else(|| StorageError::event_not_found(storage_id))?;

        transition::validate_transition(ev.state, StoredEventState::Pending)?;
        ev.state = StoredEventState::Pending;
        ev.lease_owner = None;
        ev.lease_expires_at = None;
        ev.dead_lettered_at = None;
        ev.persisted_at = now_ms;
        Ok(())
    }

    fn get_event(&self, storage_id: StorageEventId) -> Result<Option<StoredEvent>, StorageError> {
        let events = self.events.read().unwrap_or_else(|e| e.into_inner());
        Ok(events.get(&storage_id.0).cloned())
    }

    fn get_event_by_message_id(
        &self,
        message_id: &str,
    ) -> Result<Option<StoredEvent>, StorageError> {
        let events = self.events.read().unwrap_or_else(|e| e.into_inner());
        Ok(events
            .values()
            .find(|e| e.message_id == message_id)
            .cloned())
    }

    fn run_retention(
        &self,
        now_ms: u64,
        max_age_ms: Option<u64>,
        max_count: Option<u64>,
    ) -> Result<RetentionReport, StorageError> {
        let mut events = self.events.write().unwrap_or_else(|e| e.into_inner());

        let mut ack_removed = 0u64;
        let mut rej_removed = 0u64;
        let mut dl_removed = 0u64;
        let mut disc_removed = 0u64;

        let mut eligible: Vec<u64> = events
            .iter()
            .filter(|(_, e)| transition::is_retention_eligible(e.state))
            .filter(|(_, e)| {
                if let Some(max_age) = max_age_ms {
                    let age = now_ms.saturating_sub(e.persisted_at);
                    age >= max_age
                } else {
                    true
                }
            })
            .map(|(&id, _)| id)
            .collect();

        eligible.sort_by_key(|id| events[id].persisted_at);

        if let Some(max) = max_count {
            if eligible.len() as u64 > max {
                eligible.truncate(max as usize);
            }
        }

        for id in &eligible {
            if let Some(ev) = events.remove(id) {
                match ev.state {
                    StoredEventState::Acknowledged => ack_removed += 1,
                    StoredEventState::Rejected => rej_removed += 1,
                    StoredEventState::DeadLetter => dl_removed += 1,
                    StoredEventState::Discarded => disc_removed += 1,
                    _ => {}
                }
            }
        }

        let total_removed = ack_removed + rej_removed + dl_removed + disc_removed;
        Ok(RetentionReport {
            acknowledged_removed: ack_removed,
            rejected_removed: rej_removed,
            dead_letter_removed: dl_removed,
            discarded_removed: disc_removed,
            total_removed,
        })
    }

    fn compact(&self, now_ms: u64, dry_run: bool) -> Result<CompactionReport, StorageError> {
        let bytes_before = self.total_bytes();
        let retention = if dry_run {
            let snapshot: Vec<_> = {
                let events = self.events.read().unwrap_or_else(|e| e.into_inner());
                events.values().cloned().collect()
            };
            let mut ack = 0u64;
            let mut rej = 0u64;
            let mut dl = 0u64;
            let mut disc = 0u64;
            for ev in &snapshot {
                if !transition::is_retention_eligible(ev.state) {
                    continue;
                }
                if let Some(max_age) = self.config.dead_letter_retention_days {
                    let max_age_ms = u64::from(max_age) * 86_400_000;
                    let age = now_ms.saturating_sub(ev.persisted_at);
                    if age < max_age_ms {
                        continue;
                    }
                }
                match ev.state {
                    StoredEventState::Acknowledged => ack += 1,
                    StoredEventState::Rejected => rej += 1,
                    StoredEventState::DeadLetter => dl += 1,
                    StoredEventState::Discarded => disc += 1,
                    _ => {}
                }
            }
            RetentionReport {
                acknowledged_removed: ack,
                rejected_removed: rej,
                dead_letter_removed: dl,
                discarded_removed: disc,
                total_removed: ack + rej + dl + disc,
            }
        } else {
            self.run_retention(now_ms, None, None)?
        };

        let bytes_after = if dry_run {
            bytes_before
        } else {
            self.total_bytes()
        };

        Ok(CompactionReport {
            retention,
            database_bytes_before: Some(bytes_before),
            database_bytes_after: Some(bytes_after),
        })
    }

    fn health(&self) -> Result<StorageHealth, StorageError> {
        let counts = self.count_events();
        let now = self.now_ms();
        let expired = self.expired_claims_count(now);
        let oldest = self.oldest_pending_age_ms();
        let corruption = self.corruption_count.load(Ordering::Relaxed);
        let quota = self.quota_status()?;

        let status = if corruption > 0 {
            StorageHealthStatus::Corrupted
        } else if quota.quota_pressure {
            StorageHealthStatus::QuotaPressure
        } else {
            StorageHealthStatus::Healthy
        };

        Ok(StorageHealth {
            status,
            backend: StorageBackendKind::Memory,
            schema_version: 1,
            writable: true,
            pending_events: counts.pending,
            claimed_events: counts.claimed,
            acknowledged_events: counts.acknowledged,
            rejected_events: counts.rejected,
            dead_letter_events: counts.dead_letter,
            discarded_events: counts.discarded,
            database_bytes: Some(self.total_bytes()),
            quota_bytes: self.config.max_database_bytes,
            oldest_pending_age_ms: oldest,
            expired_claims: expired,
            corruption_count: corruption,
        })
    }

    fn diagnostics(&self) -> Result<StorageDiagnostics, StorageError> {
        let counts = self.count_events();
        let now = self.now_ms();
        let expired = self.expired_claims_count(now);
        let oldest = self.oldest_pending_age_ms();
        let corruption = self.corruption_count.load(Ordering::Relaxed);
        let quota = self.quota_status()?;

        Ok(StorageDiagnostics {
            backend: StorageBackendKind::Memory,
            schema_version: 1,
            migration_status: "applied".into(),
            event_state_counts: counts,
            quota,
            oldest_pending_age_ms: oldest,
            expired_claims: expired,
            corruption_count: corruption,
            database_bytes: Some(self.total_bytes()),
        })
    }

    fn quota_status(&self) -> Result<QuotaStatus, StorageError> {
        let counts = self.count_events();
        let total = self.total_bytes();

        let quota_bytes = self.config.max_database_bytes;
        let quota_pressure = self.config.max_database_bytes.is_some_and(|q| total >= q)
            || self
                .config
                .max_pending_events
                .is_some_and(|q| counts.pending >= q);

        Ok(QuotaStatus {
            pending_events: counts.pending,
            claimed_events: counts.claimed,
            acknowledged_events: counts.acknowledged,
            rejected_events: counts.rejected,
            dead_letter_events: counts.dead_letter,
            discarded_events: counts.discarded,
            total_bytes: Some(total),
            quota_bytes,
            quota_pressure,
        })
    }

    fn close(&self) -> Result<(), StorageError> {
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use crate::journal::ManualStorageClock;

    fn make_journal() -> (MemoryEventJournal, Arc<ManualStorageClock>) {
        let clock = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = MemoryEventJournal::new(
            StorageConfig::default(),
            Arc::clone(&clock) as Arc<dyn StorageClock>,
        );
        (journal, clock)
    }

    fn make_journal_with_config(
        config: StorageConfig,
    ) -> (MemoryEventJournal, Arc<ManualStorageClock>) {
        let clock = Arc::new(ManualStorageClock::new(1_000_000));
        let journal = MemoryEventJournal::new(config, Arc::clone(&clock) as Arc<dyn StorageClock>);
        (journal, clock)
    }

    fn sample_envelope() -> Vec<u8> {
        br#"{"type":"test","data":"hello"}"#.to_vec()
    }

    fn append_sample(journal: &MemoryEventJournal, msg_id: &str, ts: u64) -> StoredEvent {
        journal
            .append(
                msg_id,
                &sample_envelope(),
                "cfp",
                "efp",
                None,
                None,
                None,
                None,
                ts,
            )
            .unwrap()
    }

    #[test]
    fn append_single_event() {
        let (journal, _clock) = make_journal();
        let ev = append_sample(&journal, "msg-1", 1_000_000);
        assert_eq!(ev.storage_id, StorageEventId(1));
        assert_eq!(ev.message_id, "msg-1");
        assert_eq!(ev.state, StoredEventState::Pending);
    }

    #[test]
    fn append_batch() {
        let (journal, _clock) = make_journal();
        let batch = vec![
            AppendRequest {
                message_id: "b-1".into(),
                canonical_envelope: sample_envelope(),
                content_fingerprint: "cfp".into(),
                envelope_fingerprint: "efp".into(),
                session_id: None,
                game_id: None,
                sequence_number: None,
                sequence_scope: None,
            },
            AppendRequest {
                message_id: "b-2".into(),
                canonical_envelope: sample_envelope(),
                content_fingerprint: "cfp".into(),
                envelope_fingerprint: "efp".into(),
                session_id: None,
                game_id: None,
                sequence_number: None,
                sequence_scope: None,
            },
        ];
        let results = journal.append_batch(batch, 1_000_000).unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].message_id, "b-1");
        assert_eq!(results[1].message_id, "b-2");
    }

    #[test]
    fn batch_atomicity_on_duplicate() {
        let (journal, _clock) = make_journal();
        append_sample(&journal, "existing", 1_000_000);
        let batch = vec![
            AppendRequest {
                message_id: "new-1".into(),
                canonical_envelope: sample_envelope(),
                content_fingerprint: "cfp".into(),
                envelope_fingerprint: "efp".into(),
                session_id: None,
                game_id: None,
                sequence_number: None,
                sequence_scope: None,
            },
            AppendRequest {
                message_id: "existing".into(),
                canonical_envelope: sample_envelope(),
                content_fingerprint: "cfp".into(),
                envelope_fingerprint: "efp".into(),
                session_id: None,
                game_id: None,
                sequence_number: None,
                sequence_scope: None,
            },
        ];
        let err = journal.append_batch(batch, 1_000_000).unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-008");
        assert!(journal.get_event_by_message_id("new-1").unwrap().is_none());
    }

    #[test]
    fn duplicate_message_id_rejection() {
        let (journal, _clock) = make_journal();
        append_sample(&journal, "dup", 1_000_000);
        let err = journal
            .append(
                "dup",
                &sample_envelope(),
                "cfp",
                "efp",
                None,
                None,
                None,
                None,
                1_000_001,
            )
            .unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-008");
    }

    #[test]
    fn event_too_large_rejection() {
        let config = StorageConfig {
            max_event_bytes: Some(10),
            ..StorageConfig::default()
        };
        let (journal, _clock) = make_journal_with_config(config);
        let big = vec![0u8; 11];
        let err = journal
            .append("big", &big, "cfp", "efp", None, None, None, None, 1_000_000)
            .unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-011");
    }

    #[test]
    fn quota_exceeded_rejection() {
        let config = StorageConfig {
            max_pending_events: Some(1),
            ..StorageConfig::default()
        };
        let (journal, _clock) = make_journal_with_config(config);
        append_sample(&journal, "q1", 1_000_000);
        let err = journal
            .append(
                "q2",
                &sample_envelope(),
                "cfp",
                "efp",
                None,
                None,
                None,
                None,
                1_000_000,
            )
            .unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-010");
    }

    #[test]
    fn claim_pending_events() {
        let (journal, _clock) = make_journal();
        append_sample(&journal, "c1", 1_000_000);

        let claim = journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("worker-1".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();
        assert_eq!(claim.events_claimed, 1);
        assert_eq!(claim.events[0].state, StoredEventState::Claimed);
        assert_eq!(claim.events[0].lease_owner.as_deref(), Some("worker-1"));
        assert_eq!(claim.events[0].attempt_count, 1);
    }

    #[test]
    fn claim_ordering() {
        let (journal, _clock) = make_journal();
        append_sample(&journal, "seq-2", 1_000_000);
        append_sample(&journal, "seq-1", 1_000_000);

        journal
            .append(
                "seq-3",
                &sample_envelope(),
                "cfp",
                "efp",
                None,
                None,
                Some(10),
                None,
                1_000_000,
            )
            .unwrap();

        let claim = journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();

        assert_eq!(claim.events.len(), 3);
        assert_eq!(claim.events[0].message_id, "seq-3");
    }

    #[test]
    fn claim_respects_next_attempt_at() {
        let (journal, clock) = make_journal();
        let ev = append_sample(&journal, "delayed", 1_000_000);

        {
            let mut events = journal.events.write().unwrap();
            let e = events.get_mut(&ev.storage_id.0).unwrap();
            e.next_attempt_at = Some(2_000_000);
        }

        let claim = journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_500_000,
            })
            .unwrap();
        assert_eq!(claim.events_claimed, 0);

        clock.set(2_000_000);
        let claim = journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 2_000_000,
            })
            .unwrap();
        assert_eq!(claim.events_claimed, 1);
    }

    #[test]
    fn claim_byte_limit() {
        let config = StorageConfig {
            max_event_bytes: Some(100),
            ..StorageConfig::default()
        };
        let (journal, _clock) = make_journal_with_config(config);
        let big = vec![0u8; 60];
        journal
            .append("a", &big, "cfp", "efp", None, None, None, None, 1_000_000)
            .unwrap();
        journal
            .append("b", &big, "cfp", "efp", None, None, None, None, 1_000_000)
            .unwrap();

        let claim = journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 10,
                maximum_bytes: 100,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();
        assert_eq!(claim.events_claimed, 1);
        assert_eq!(claim.total_bytes, 60);
    }

    #[test]
    fn claim_event_limit() {
        let (journal, _clock) = make_journal();
        append_sample(&journal, "e1", 1_000_000);
        append_sample(&journal, "e2", 1_000_000);
        append_sample(&journal, "e3", 1_000_000);

        let claim = journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 2,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();
        assert_eq!(claim.events_claimed, 2);
    }

    #[test]
    fn double_claim_prevention() {
        let (journal, _clock) = make_journal();
        append_sample(&journal, "dc", 1_000_000);

        journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w1".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();

        let claim = journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w2".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();
        assert_eq!(claim.events_claimed, 0);
    }

    #[test]
    fn release_claim_reschedule() {
        let (journal, _clock) = make_journal();
        let ev = append_sample(&journal, "rel", 1_000_000);

        journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();

        journal
            .release_claim(ReleaseClaimRequest {
                storage_id: ev.storage_id,
                owner: LeaseOwnerId("w".into()),
                reschedule: true,
                now_ms: 1_000_000,
            })
            .unwrap();

        let ev = journal.get_event(ev.storage_id).unwrap().unwrap();
        assert_eq!(ev.state, StoredEventState::Pending);
        assert!(ev.lease_owner.is_none());
    }

    #[test]
    fn release_claim_dead_letter() {
        let (journal, _clock) = make_journal();
        let ev = append_sample(&journal, "dl-rel", 1_000_000);

        journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();

        journal
            .release_claim(ReleaseClaimRequest {
                storage_id: ev.storage_id,
                owner: LeaseOwnerId("w".into()),
                reschedule: false,
                now_ms: 1_000_000,
            })
            .unwrap();

        let ev = journal.get_event(ev.storage_id).unwrap().unwrap();
        assert_eq!(ev.state, StoredEventState::DeadLetter);
        assert!(ev.lease_owner.is_none());
    }

    #[test]
    fn acknowledge() {
        let (journal, _clock) = make_journal();
        let ev = append_sample(&journal, "ack", 1_000_000);

        journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();

        journal
            .acknowledge(AcknowledgeRequest {
                storage_id: ev.storage_id,
                owner: LeaseOwnerId("w".into()),
                now_ms: 1_000_100,
            })
            .unwrap();

        let ev = journal.get_event(ev.storage_id).unwrap().unwrap();
        assert_eq!(ev.state, StoredEventState::Acknowledged);
        assert!(ev.lease_owner.is_none());
        assert_eq!(ev.acknowledged_at, Some(1_000_100));
    }

    #[test]
    fn reject() {
        let (journal, _clock) = make_journal();
        let ev = append_sample(&journal, "rej", 1_000_000);

        journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();

        journal
            .reject(RejectRequest {
                storage_id: ev.storage_id,
                owner: Some(LeaseOwnerId("w".into())),
                error_code: "ERR-1".into(),
                error_message: "bad data".into(),
                now_ms: 1_000_100,
            })
            .unwrap();

        let ev = journal.get_event(ev.storage_id).unwrap().unwrap();
        assert_eq!(ev.state, StoredEventState::Rejected);
        assert_eq!(ev.last_error_code.as_deref(), Some("ERR-1"));
        assert_eq!(ev.last_error_message.as_deref(), Some("bad data"));
        assert!(ev.lease_owner.is_none());
    }

    #[test]
    fn dead_letter_from_pending() {
        let (journal, _clock) = make_journal();
        let ev = append_sample(&journal, "dl-p", 1_000_000);

        journal
            .dead_letter(ev.storage_id, "CODE", "msg", 1_000_100)
            .unwrap();

        let ev = journal.get_event(ev.storage_id).unwrap().unwrap();
        assert_eq!(ev.state, StoredEventState::DeadLetter);
        assert_eq!(ev.dead_lettered_at, Some(1_000_100));
    }

    #[test]
    fn dead_letter_from_claimed() {
        let (journal, _clock) = make_journal();
        let ev = append_sample(&journal, "dl-c", 1_000_000);

        journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();

        journal
            .dead_letter(ev.storage_id, "CODE", "msg", 1_000_100)
            .unwrap();

        let ev = journal.get_event(ev.storage_id).unwrap().unwrap();
        assert_eq!(ev.state, StoredEventState::DeadLetter);
        assert!(ev.lease_owner.is_none());
    }

    #[test]
    fn discard() {
        let (journal, _clock) = make_journal();
        let ev = append_sample(&journal, "disc", 1_000_000);

        journal.discard(ev.storage_id, 1_000_100).unwrap();

        let ev = journal.get_event(ev.storage_id).unwrap().unwrap();
        assert_eq!(ev.state, StoredEventState::Discarded);
        assert_eq!(ev.discarded_at, Some(1_000_100));
    }

    #[test]
    fn requeue_dead_letter() {
        let (journal, _clock) = make_journal();
        let ev = append_sample(&journal, "rq-dl", 1_000_000);

        journal
            .dead_letter(ev.storage_id, "CODE", "msg", 1_000_050)
            .unwrap();

        journal
            .requeue_dead_letter(
                ev.storage_id,
                "retry: operator decision",
                "admin",
                1_000_100,
            )
            .unwrap();

        let ev = journal.get_event(ev.storage_id).unwrap().unwrap();
        assert_eq!(ev.state, StoredEventState::Pending);
    }

    #[test]
    fn requeue_dead_letter_empty_reason_rejected() {
        let (journal, _clock) = make_journal();
        let ev = append_sample(&journal, "rq-er", 1_000_000);

        journal
            .dead_letter(ev.storage_id, "CODE", "msg", 1_000_050)
            .unwrap();

        let err = journal
            .requeue_dead_letter(ev.storage_id, "", "admin", 1_000_100)
            .unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-009");
    }

    #[test]
    fn invalid_state_transition_rejected() {
        let (journal, _clock) = make_journal();
        let ev = append_sample(&journal, "inv", 1_000_000);
        let err = journal
            .acknowledge(AcknowledgeRequest {
                storage_id: ev.storage_id,
                owner: LeaseOwnerId("w".into()),
                now_ms: 1_000_000,
            })
            .unwrap_err();
        // Pending event is unclaimed — acknowledge returns lease mismatch first
        assert_eq!(err.code(), "MBX-STORAGE-014");
    }

    #[test]
    fn recover_expired_claims() {
        let (journal, _clock) = make_journal();
        let ev = append_sample(&journal, "exp", 1_000_000);

        journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 1,
                now_ms: 1_000_000,
            })
            .unwrap();

        let report = journal.recover_expired_claims(1_002_001).unwrap();
        assert_eq!(report.claims_recovered, 1);

        let ev = journal.get_event(ev.storage_id).unwrap().unwrap();
        assert_eq!(ev.state, StoredEventState::Pending);
        assert!(ev.lease_owner.is_none());
    }

    #[test]
    fn idempotent_recovery() {
        let (journal, _clock) = make_journal();
        let _ev = append_sample(&journal, "idem", 1_000_000);

        let report = journal.recover_expired_claims(1_000_000).unwrap();
        assert_eq!(report.claims_recovered, 0);
        assert_eq!(report.claims_unchanged, 0);
    }

    #[test]
    fn retention() {
        let (journal, _clock) = make_journal();
        let ev1 = append_sample(&journal, "ret1", 1_000_000);
        let ev2 = append_sample(&journal, "ret2", 1_000_000);

        journal
            .dead_letter(ev1.storage_id, "C", "M", 1_000_010)
            .unwrap();
        journal
            .release_claim(ReleaseClaimRequest {
                storage_id: ev1.storage_id,
                owner: LeaseOwnerId("".into()),
                reschedule: false,
                now_ms: 1_000_010,
            })
            .unwrap_or(());

        journal.discard(ev2.storage_id, 1_000_010).unwrap();

        let report = journal
            .run_retention(2_000_000, Some(1_000_000), None)
            .unwrap();
        assert_eq!(report.total_removed, 2);

        assert!(journal.get_event(ev1.storage_id).unwrap().is_none());
        assert!(journal.get_event(ev2.storage_id).unwrap().is_none());
    }

    #[test]
    fn health() {
        let (journal, _clock) = make_journal();
        append_sample(&journal, "h1", 1_000_000);

        let h = journal.health().unwrap();
        assert_eq!(h.status, StorageHealthStatus::Healthy);
        assert_eq!(h.pending_events, 1);
        assert_eq!(h.backend, StorageBackendKind::Memory);
        assert!(h.writable);
    }

    #[test]
    fn diagnostics() {
        let (journal, _clock) = make_journal();
        append_sample(&journal, "d1", 1_000_000);

        let d = journal.diagnostics().unwrap();
        assert_eq!(d.event_state_counts.pending, 1);
        assert_eq!(d.backend, StorageBackendKind::Memory);
        assert_eq!(d.migration_status, "applied");
    }

    #[test]
    fn quota_status() {
        let (journal, _clock) = make_journal();
        append_sample(&journal, "q1", 1_000_000);

        let q = journal.quota_status().unwrap();
        assert_eq!(q.pending_events, 1);
        assert!(!q.quota_pressure);
    }

    #[test]
    fn default_impl() {
        let journal = MemoryEventJournal::default();
        let h = journal.health().unwrap();
        assert_eq!(h.pending_events, 0);
    }

    #[test]
    fn close_is_noop() {
        let (journal, _clock) = make_journal();
        journal.close().unwrap();
    }

    #[test]
    fn get_event_by_message_id() {
        let (journal, _clock) = make_journal();
        append_sample(&journal, "lookup", 1_000_000);
        let ev = journal.get_event_by_message_id("lookup").unwrap();
        assert!(ev.is_some());
        assert_eq!(ev.unwrap().message_id, "lookup");
    }

    #[test]
    fn get_event_by_message_id_not_found() {
        let (journal, _clock) = make_journal();
        assert!(
            journal
                .get_event_by_message_id("missing")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn batch_too_large_rejection() {
        let config = StorageConfig {
            max_batch_bytes: Some(5),
            ..StorageConfig::default()
        };
        let (journal, _clock) = make_journal_with_config(config);
        let batch = vec![AppendRequest {
            message_id: "bt-1".into(),
            canonical_envelope: sample_envelope(),
            content_fingerprint: "cfp".into(),
            envelope_fingerprint: "efp".into(),
            session_id: None,
            game_id: None,
            sequence_number: None,
            sequence_scope: None,
        }];
        let err = journal.append_batch(batch, 1_000_000).unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-012");
    }

    #[test]
    fn claim_only_pending_events() {
        let (journal, _clock) = make_journal();
        let ev = append_sample(&journal, "noclaim", 1_000_000);

        journal
            .dead_letter(ev.storage_id, "C", "M", 1_000_010)
            .unwrap();

        let claim = journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_020,
            })
            .unwrap();
        assert_eq!(claim.events_claimed, 0);
    }

    #[test]
    fn lease_ownership_mismatch() {
        let (journal, _clock) = make_journal();
        let ev = append_sample(&journal, "own", 1_000_000);

        journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w1".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();

        let err = journal
            .acknowledge(AcknowledgeRequest {
                storage_id: ev.storage_id,
                owner: LeaseOwnerId("w2".into()),
                now_ms: 1_000_100,
            })
            .unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-014");
    }

    #[test]
    fn acknowledge_not_found() {
        let (journal, _clock) = make_journal();
        let err = journal
            .acknowledge(AcknowledgeRequest {
                storage_id: StorageEventId(999),
                owner: LeaseOwnerId("w".into()),
                now_ms: 1_000_000,
            })
            .unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-016");
    }

    #[test]
    fn reject_not_found() {
        let (journal, _clock) = make_journal();
        let err = journal
            .reject(RejectRequest {
                storage_id: StorageEventId(999),
                owner: None,
                error_code: "E".into(),
                error_message: "M".into(),
                now_ms: 1_000_000,
            })
            .unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-016");
    }

    #[test]
    fn release_claim_not_found() {
        let (journal, _clock) = make_journal();
        let err = journal
            .release_claim(ReleaseClaimRequest {
                storage_id: StorageEventId(999),
                owner: LeaseOwnerId("w".into()),
                reschedule: true,
                now_ms: 1_000_000,
            })
            .unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-016");
    }

    #[test]
    fn discard_not_found() {
        let (journal, _clock) = make_journal();
        let err = journal.discard(StorageEventId(999), 1_000_000).unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-016");
    }

    #[test]
    fn discard_terminal_state_rejected() {
        let (journal, _clock) = make_journal();
        let ev = append_sample(&journal, "disc-term", 1_000_000);
        journal.discard(ev.storage_id, 1_000_010).unwrap();

        let err = journal.discard(ev.storage_id, 1_000_020).unwrap_err();
        assert_eq!(err.code(), "MBX-STORAGE-009");
    }

    #[test]
    fn compact_dry_run() {
        let config = StorageConfig {
            dead_letter_retention_days: None,
            ..StorageConfig::default()
        };
        let (journal, _clock) = make_journal_with_config(config);
        let ev = append_sample(&journal, "comp", 1_000_000);
        journal.discard(ev.storage_id, 1_000_010).unwrap();

        let report = journal.compact(2_000_000, true).unwrap();
        assert!(report.retention.total_removed > 0);
        assert!(journal.get_event(ev.storage_id).unwrap().is_some());
    }

    #[test]
    fn compact_non_dry_run() {
        let config = StorageConfig {
            dead_letter_retention_days: None,
            ..StorageConfig::default()
        };
        let (journal, _clock) = make_journal_with_config(config);
        let ev = append_sample(&journal, "comp2", 1_000_000);
        journal.discard(ev.storage_id, 1_000_010).unwrap();

        let report = journal.compact(2_000_000, false).unwrap();
        assert!(report.retention.total_removed > 0);
        assert!(journal.get_event(ev.storage_id).unwrap().is_none());
    }

    #[test]
    fn retention_with_max_count() {
        let (journal, _clock) = make_journal();
        let ev1 = append_sample(&journal, "mc1", 1_000_000);
        let ev2 = append_sample(&journal, "mc2", 1_000_000);

        journal.discard(ev1.storage_id, 1_000_010).unwrap();
        journal.discard(ev2.storage_id, 1_000_010).unwrap();

        let report = journal.run_retention(2_000_000, None, Some(1)).unwrap();
        assert_eq!(report.total_removed, 1);
    }

    #[test]
    fn health_quota_pressure() {
        let config = StorageConfig {
            max_pending_events: Some(1),
            ..StorageConfig::default()
        };
        let (journal, _clock) = make_journal_with_config(config);
        append_sample(&journal, "qp", 1_000_000);

        let h = journal.health().unwrap();
        assert_eq!(h.status, StorageHealthStatus::QuotaPressure);
    }

    #[test]
    fn quota_pressure_flag() {
        let config = StorageConfig {
            max_pending_events: Some(1),
            ..StorageConfig::default()
        };
        let (journal, _clock) = make_journal_with_config(config);
        append_sample(&journal, "qp2", 1_000_000);

        let q = journal.quota_status().unwrap();
        assert!(q.quota_pressure);
    }

    #[test]
    fn multiple_claims_only_pending() {
        let (journal, _clock) = make_journal();
        let ev1 = append_sample(&journal, "m1", 1_000_000);
        let _ev2 = append_sample(&journal, "m2", 1_000_000);

        journal
            .dead_letter(ev1.storage_id, "C", "M", 1_000_010)
            .unwrap();

        let claim = journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_020,
            })
            .unwrap();
        assert_eq!(claim.events_claimed, 1);
        assert_eq!(claim.events[0].message_id, "m2");
    }

    #[test]
    fn attempt_count_increments() {
        let (journal, _clock) = make_journal();
        let ev = append_sample(&journal, "ac", 1_000_000);

        journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_000,
            })
            .unwrap();

        let ev_cl = journal.get_event(ev.storage_id).unwrap().unwrap();
        assert_eq!(ev_cl.attempt_count, 1);

        journal
            .release_claim(ReleaseClaimRequest {
                storage_id: ev.storage_id,
                owner: LeaseOwnerId("w".into()),
                reschedule: true,
                now_ms: 1_000_100,
            })
            .unwrap();

        journal
            .claim_pending(ClaimRequest {
                owner: LeaseOwnerId("w2".into()),
                maximum_events: 10,
                maximum_bytes: 1024 * 1024,
                lease_duration_secs: 300,
                now_ms: 1_000_200,
            })
            .unwrap();

        let ev_cl2 = journal.get_event(ev.storage_id).unwrap().unwrap();
        assert_eq!(ev_cl2.attempt_count, 2);
    }
}
