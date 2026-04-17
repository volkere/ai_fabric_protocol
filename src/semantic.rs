//! Transportagnostische Semantik v1: Nachrichten-Lebenszyklus und Capability-Bits.
//!
//! Detaillierte Beschreibung: `docs/02_PROTOCOL_SEMANTICS.md`.

use crate::constants::MsgType;

/// Feature-Bits für `HelloPayload.features` / NEGOTIATE-Erweiterungen (v1-Startset).
pub mod feature_bits {
    pub const COMPRESSION_ZSTD: u32 = 1 << 0;
    pub const ENCRYPTION_REQUIRED: u32 = 1 << 1;
    pub const TRACE_METADATA: u32 = 1 << 2;
    pub const BATCHING_ADAPTIVE: u32 = 1 << 3;
}

/// Minimaler Handshake-Zustand auf einer Seite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionPhase {
    Idle,
    HelloExchanged,
    Negotiated,
    Ready,
}

impl SessionPhase {
    /// Vereinfachter Zustandsautomat für Tests und Integration.
    pub fn on_msg(self, msg: MsgType) -> Option<Self> {
        use MsgType::*;
        match (self, msg) {
            (SessionPhase::Idle, Hello) => Some(SessionPhase::HelloExchanged),
            (SessionPhase::HelloExchanged, Negotiate) => Some(SessionPhase::Negotiated),
            (SessionPhase::Negotiated, LinkProbe) => Some(SessionPhase::Ready),
            (SessionPhase::Negotiated, Send | SendPart | Ack | Nack | Heartbeat | CreditUpdate) => {
                Some(SessionPhase::Ready)
            }
            (SessionPhase::Ready, _) => Some(SessionPhase::Ready),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handshake_happy_path() {
        let mut p = SessionPhase::Idle;
        p = p.on_msg(MsgType::Hello).unwrap();
        p = p.on_msg(MsgType::Negotiate).unwrap();
        p = p.on_msg(MsgType::Send).unwrap();
        assert_eq!(p, SessionPhase::Ready);
    }
}
