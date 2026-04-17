# adapter-architektur: exo und knut

## trennung

| schicht | verantwortung |
|---------|----------------|
| **protokollkern** (dieses crate) | header, wire-framing, semantik, pathselector, credits, retry-helfer |
| **`FabricTransport`** | bytes über tb-, uds- oder tcp+tls-kanal senden/empfangen |
| **`DualPathTransport`** | wählt anhand `SelectedPath` die konkrete instanz (`tb` vs. `remote`) |

## exo vs. knut

- beide implementieren `FabricTransport` für ihre jeweiligen os-/laufzeit-apis.
- `TransportKind` dient telemetrie und debug (`ThunderboltLocal` | `UdsLocal` | `RemoteTcpTls`).
- `RuntimeId::Exo` / `RuntimeId::Knut` sind nur markierungen für build-varianten oder logs.

## fabriclinkmanager (plan §4.1)

gehört in die integrationsschicht (nicht in diesem crate): port-/peer-mapping, hotplug → stabile peer-id, dann verbindungsaufbau mit mtls und anschließendem hello/negotiate.
