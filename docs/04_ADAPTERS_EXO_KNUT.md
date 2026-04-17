# Adapter-Architektur: exo und knut

## Trennung

| Schicht | Verantwortung |
|---------|----------------|
| **Protokollkern** (dieses Crate) | Header, Wire-Framing, Semantik, PathSelector, Credits, Retry-Helfer |
| **`FabricTransport`** | Bytes über TB-, UDS- oder TCP+TLS-Kanal senden/empfangen |
| **`DualPathTransport`** | Wählt anhand `SelectedPath` die konkrete Instanz (`tb` vs. `remote`) |

## exo vs. knut

- Beide implementieren `FabricTransport` für ihre jeweiligen OS-/Laufzeit-APIs.
- `TransportKind` dient Telemetrie und Debug (`ThunderboltLocal` | `UdsLocal` | `RemoteTcpTls`).
- `RuntimeId::Exo` / `RuntimeId::Knut` sind nur Markierungen für Build-Varianten oder Logs.

## FabricLinkManager (Plan §4.1)

Gehört in die Integrationsschicht (nicht in diesem Crate): Port-/Peer-Mapping, Hotplug → stabile Peer-ID, dann Verbindungsaufbau mit mTLS und anschließendem HELLO/NEGOTIATE.
