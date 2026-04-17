//! Session-Resume / Duplikat-Erkennung (Plan 10.7): akzeptierte Sequenz pro Stream.

use crate::frame::SEND_IDEMPOTENCY_KEY_LEN;
use std::collections::{HashMap, HashSet};

/// Empfängerseite: letzte bestätigte `seq` pro `stream_id`.
#[derive(Debug, Default)]
pub struct InboundStreamState {
    last_acked_seq: HashMap<u32, u32>,
}

impl InboundStreamState {
    pub fn last_acked(&self, stream_id: u32) -> Option<u32> {
        self.last_acked_seq.get(&stream_id).copied()
    }

    /// `true`, wenn `seq` neu ist und verarbeitet werden soll (`seq > last_acked`).
    pub fn should_accept(&self, stream_id: u32, seq: u32) -> bool {
        match self.last_acked_seq.get(&stream_id) {
            None => true,
            Some(last) => seq > *last,
        }
    }

    pub fn record_ack(&mut self, stream_id: u32, ack_seq: u32) {
        self.last_acked_seq
            .entry(stream_id)
            .and_modify(|v| *v = (*v).max(ack_seq))
            .or_insert(ack_seq);
    }
}

/// Begrenzter Speicher für bereits gesehene Idempotency-Keys (Duplicate SEND).
#[derive(Debug)]
pub struct IdempotencyCache {
    seen: HashSet<[u8; SEND_IDEMPOTENCY_KEY_LEN]>,
    max_entries: usize,
}

impl IdempotencyCache {
    pub fn new(max_entries: usize) -> Self {
        Self {
            seen: HashSet::new(),
            max_entries: max_entries.max(1),
        }
    }

    /// `true`, wenn der Key **neu** ist (Operation ausführen); `false` = Duplikat.
    pub fn check_or_insert(&mut self, key: &[u8; SEND_IDEMPOTENCY_KEY_LEN]) -> bool {
        if self.seen.contains(key) {
            return false;
        }
        if self.seen.len() >= self.max_entries {
            self.seen.clear();
        }
        self.seen.insert(*key);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_duplicate_or_old_seq() {
        let mut s = InboundStreamState::default();
        assert!(s.should_accept(1, 1));
        s.record_ack(1, 1);
        assert!(!s.should_accept(1, 1));
        assert!(!s.should_accept(1, 0));
        assert!(s.should_accept(1, 2));
    }

    #[test]
    fn idempotency_cache_detects_duplicate() {
        let mut c = IdempotencyCache::new(16);
        let k = [7u8; SEND_IDEMPOTENCY_KEY_LEN];
        assert!(c.check_or_insert(&k));
        assert!(!c.check_or_insert(&k));
    }
}
