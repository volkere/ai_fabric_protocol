//! Session-Resume / Duplikat-Erkennung (Plan 10.7): akzeptierte Sequenz pro Stream.

use crate::frame::SEND_IDEMPOTENCY_KEY_LEN;
use std::collections::{HashMap, HashSet, VecDeque};

/// `a` liegt in Seriennummer-Arithmetik (RFC 1982) nach `b`: weniger als 2^31 voraus,
/// einschließlich des Überlaufs von `u32::MAX` auf 0.
fn seq_after(a: u32, b: u32) -> bool {
    (a.wrapping_sub(b) as i32) > 0
}

/// Empfängerseite: letzte bestätigte `seq` pro `stream_id`.
///
/// Einträge bleiben bis `close_stream`; der Adapter gibt sie bei `CANCEL` oder Stream-Ende frei.
#[derive(Debug, Default)]
pub struct InboundStreamState {
    last_acked_seq: HashMap<u32, u32>,
}

impl InboundStreamState {
    pub fn last_acked(&self, stream_id: u32) -> Option<u32> {
        self.last_acked_seq.get(&stream_id).copied()
    }

    /// `true`, wenn `seq` neu ist und verarbeitet werden soll (`seq` nach `last_acked`).
    pub fn should_accept(&self, stream_id: u32, seq: u32) -> bool {
        match self.last_acked_seq.get(&stream_id) {
            None => true,
            Some(last) => seq_after(seq, *last),
        }
    }

    pub fn record_ack(&mut self, stream_id: u32, ack_seq: u32) {
        self.last_acked_seq
            .entry(stream_id)
            .and_modify(|v| {
                if seq_after(ack_seq, *v) {
                    *v = ack_seq;
                }
            })
            .or_insert(ack_seq);
    }

    /// Gibt den Zustand eines beendeten Streams frei; liefert die letzte bestätigte `seq`.
    pub fn close_stream(&mut self, stream_id: u32) -> Option<u32> {
        self.last_acked_seq.remove(&stream_id)
    }

    pub fn tracked_streams(&self) -> usize {
        self.last_acked_seq.len()
    }
}

/// Begrenzter Speicher für bereits gesehene Idempotency-Keys (Duplicate SEND).
///
/// Erkannt werden garantiert die letzten `max_entries` neuen Keys. Bei voller Kapazität
/// wird nur der älteste Key verdrängt (FIFO); ein Duplikat verlängert seine Lebensdauer nicht.
#[derive(Debug)]
pub struct IdempotencyCache {
    seen: HashSet<[u8; SEND_IDEMPOTENCY_KEY_LEN]>,
    order: VecDeque<[u8; SEND_IDEMPOTENCY_KEY_LEN]>,
    max_entries: usize,
}

impl IdempotencyCache {
    pub fn new(max_entries: usize) -> Self {
        let max_entries = max_entries.max(1);
        Self {
            seen: HashSet::with_capacity(max_entries),
            order: VecDeque::with_capacity(max_entries),
            max_entries,
        }
    }

    /// `true`, wenn der Key **neu** ist (Operation ausführen); `false` = Duplikat.
    pub fn check_or_insert(&mut self, key: &[u8; SEND_IDEMPOTENCY_KEY_LEN]) -> bool {
        if self.seen.contains(key) {
            return false;
        }
        if self.order.len() >= self.max_entries {
            if let Some(oldest) = self.order.pop_front() {
                self.seen.remove(&oldest);
            }
        }
        self.seen.insert(*key);
        self.order.push_back(*key);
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
    fn seq_survives_u32_wraparound() {
        let mut s = InboundStreamState::default();
        s.record_ack(1, u32::MAX);
        assert!(s.should_accept(1, 0));
        s.record_ack(1, 0);
        assert_eq!(s.last_acked(1), Some(0));
        assert!(!s.should_accept(1, u32::MAX));
        s.record_ack(1, u32::MAX);
        assert_eq!(s.last_acked(1), Some(0));
    }

    #[test]
    fn close_stream_releases_state() {
        let mut s = InboundStreamState::default();
        s.record_ack(1, 5);
        s.record_ack(2, 7);
        assert_eq!(s.tracked_streams(), 2);
        assert_eq!(s.close_stream(1), Some(5));
        assert_eq!(s.tracked_streams(), 1);
        assert!(s.should_accept(1, 1));
    }

    #[test]
    fn idempotency_cache_detects_duplicate() {
        let mut c = IdempotencyCache::new(16);
        let k = [7u8; SEND_IDEMPOTENCY_KEY_LEN];
        assert!(c.check_or_insert(&k));
        assert!(!c.check_or_insert(&k));
    }

    #[test]
    fn idempotency_cache_evicts_only_oldest_key() {
        let mut c = IdempotencyCache::new(3);
        let [a, b, cc, d] = [
            [1u8; SEND_IDEMPOTENCY_KEY_LEN],
            [2; SEND_IDEMPOTENCY_KEY_LEN],
            [3; SEND_IDEMPOTENCY_KEY_LEN],
            [4; SEND_IDEMPOTENCY_KEY_LEN],
        ];
        assert!(c.check_or_insert(&a));
        assert!(c.check_or_insert(&b));
        assert!(c.check_or_insert(&cc));
        assert!(c.check_or_insert(&d));
        assert!(!c.check_or_insert(&b));
        assert!(!c.check_or_insert(&cc));
        assert!(!c.check_or_insert(&d));
        assert!(c.check_or_insert(&a));
    }

    #[test]
    fn idempotency_cache_duplicate_does_not_refresh_key() {
        let mut c = IdempotencyCache::new(3);
        let [a, b, cc, d] = [
            [1u8; SEND_IDEMPOTENCY_KEY_LEN],
            [2; SEND_IDEMPOTENCY_KEY_LEN],
            [3; SEND_IDEMPOTENCY_KEY_LEN],
            [4; SEND_IDEMPOTENCY_KEY_LEN],
        ];
        assert!(c.check_or_insert(&a));
        assert!(c.check_or_insert(&b));
        assert!(c.check_or_insert(&cc));
        assert!(!c.check_or_insert(&a));
        assert!(c.check_or_insert(&d));
        assert!(!c.check_or_insert(&b));
        assert!(!c.check_or_insert(&cc));
        assert!(c.check_or_insert(&a));
    }
}
