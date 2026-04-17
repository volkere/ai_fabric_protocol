//! Credit-basierte Backpressure und adaptives Batching (Plan §5).

/// Fenster in **Bytes**, das der Empfänger dem Sender noch gewährt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CreditWindow {
    pub stream_id: u32,
    pub credits_bytes: u32,
}

impl CreditWindow {
    pub const PAYLOAD_SIZE: usize = 4 + 4;

    pub fn encode(&self) -> [u8; Self::PAYLOAD_SIZE] {
        let mut b = [0u8; Self::PAYLOAD_SIZE];
        b[0..4].copy_from_slice(&self.stream_id.to_le_bytes());
        b[4..8].copy_from_slice(&self.credits_bytes.to_le_bytes());
        b
    }

    pub fn decode(slice: &[u8]) -> Option<Self> {
        if slice.len() < Self::PAYLOAD_SIZE {
            return None;
        }
        Some(Self {
            stream_id: u32::from_le_bytes(slice[0..4].try_into().ok()?),
            credits_bytes: u32::from_le_bytes(slice[4..8].try_into().ok()?),
        })
    }
}

/// Heuristik für Batch-Größe: Ziel-Latenz vs. Queue-Tiefe (Startwerte, tunen im Betrieb).
#[derive(Debug, Clone)]
pub struct AdaptiveBatchConfig {
    pub target_latency_ms: f32,
    pub max_batch_bytes: u32,
    pub min_batch_bytes: u32,
}

impl Default for AdaptiveBatchConfig {
    fn default() -> Self {
        Self {
            target_latency_ms: 1.0,
            max_batch_bytes: 256 * 1024,
            min_batch_bytes: 512,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AdaptiveBatchState {
    pub queue_depth_bytes: u32,
    pub recent_p95_queue_ms: f32,
}

impl AdaptiveBatchState {
    /// Nächste Batch-Größe in Bytes (grobe Heuristik).
    pub fn next_batch_bytes(&self, cfg: &AdaptiveBatchConfig) -> u32 {
        if self.recent_p95_queue_ms > cfg.target_latency_ms * 2.0 {
            return cfg.min_batch_bytes;
        }
        let scale = (self.queue_depth_bytes.min(cfg.max_batch_bytes))
            .max(cfg.min_batch_bytes);
        scale.min(cfg.max_batch_bytes)
    }
}
