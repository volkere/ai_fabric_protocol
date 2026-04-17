//! Transport-Adapter: exo/knut kapseln TB- vs. Remote-Pfad; Protokollkern bleibt identisch.

use crate::constants::SelectedPath;

/// Physische / logische Transportart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransportKind {
    ThunderboltLocal,
    UdsLocal,
    RemoteTcpTls,
}

/// Ein bidirektionaler Kanal (exo/knut implementieren dies).
pub trait FabricTransport: Send {
    fn kind(&self) -> TransportKind;

    /// Blockierend oder async-gestützt je nach Laufzeit — Signatur minimal für Referenz.
    fn send(&mut self, bytes: &[u8]) -> Result<(), TransportError>;

    fn recv(&mut self, buf: &mut [u8]) -> Result<usize, TransportError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportError {
    Io(&'static str),
    Closed,
    WouldBlock,
}

/// Ordnet `SelectedPath` der konkreten Transport-Instanz zu (Betrieb: zwei Kanäle pro Peer).
pub struct DualPathTransport<Tb: FabricTransport, Rm: FabricTransport> {
    pub tb: Tb,
    pub remote: Rm,
}

impl<Tb: FabricTransport, Rm: FabricTransport> DualPathTransport<Tb, Rm> {
    pub fn send_on(&mut self, path: SelectedPath, bytes: &[u8]) -> Result<(), TransportError> {
        match path {
            SelectedPath::TbLocal => self.tb.send(bytes),
            SelectedPath::RemoteTcp => self.remote.send(bytes),
        }
    }
}

/// Platzhalter-IDs für Integrations-Builds (exo/knut ersetzen durch echte Tags).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeId {
    Exo,
    Knut,
}
