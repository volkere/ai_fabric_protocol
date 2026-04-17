//! Sicherheitsmodell v1 (Betrieb) — Rahmenbedingungen, keine Krypto-Implementierung hier.

/// Checkliste vor Produktions-Verkehr.
#[derive(Debug, Clone)]
pub struct SecurityChecklist {
    pub mtls_required: bool,
    pub peer_identity_binding: bool,
    pub replay_window_enabled: bool,
    pub rate_limit_per_peer: bool,
    pub key_rotation_playbook: bool,
}

impl Default for SecurityChecklist {
    fn default() -> Self {
        Self {
            mtls_required: true,
            peer_identity_binding: true,
            replay_window_enabled: true,
            rate_limit_per_peer: true,
            key_rotation_playbook: true,
        }
    }
}

impl SecurityChecklist {
    pub fn production_ready(&self) -> bool {
        self.mtls_required
            && self.peer_identity_binding
            && self.replay_window_enabled
            && self.rate_limit_per_peer
            && self.key_rotation_playbook
    }
}
