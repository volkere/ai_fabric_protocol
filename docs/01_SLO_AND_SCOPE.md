# SLOs und v1-Nicht-Ziele (exo + knut)

## Topologie-Annahme

- Primär: **Thunderbolt-4/5-Mesh** (3–8 Nodes), statisches Peer-Set.
- Ergänzend: **Remote-Nodes** über **TCP+TLS** (v1).

## SLO-Ziele (Startwerte, zu messen und zu tunen)

### TB-Lokalpfad (`tbLocal`)

| Metrik | Ziel (v1-Entwurf) |
|--------|-------------------|
| p50 Einweg-Latenz Control | &lt; 0,5 ms (pro Hop, Zielgröße) |
| p95 Latenz interaktive Nachricht | &lt; 2 ms Queue-Delay-Schwelle für Überlast-Erkennung |
| Jitter (p99) | niedrig; Ausreißer triggern Pfadwechsel-Policy |
| Durchsatz Data-Plane | maximal Hardware/OS nahe Zero-Copy |
| Verfügbarkeit | Hotplug/Flap: kontrollierter Failover, kein Retry-Sturm |

### Remote-Pfad (`remoteTcp`)

| Metrik | Ziel (v1-Entwurf) |
|--------|-------------------|
| p99 RTT | Degradation wenn **&gt; 40 ms** (Policy) |
| Retransmit-Anteil | Degradation wenn **&gt; 2 %** |
| Tail-Latenz | bewusst lockerer als TB; Priorität **Robustheit** |

### Gemeinsam

- Fehlerrate: nach Retry-Budget `ERR_TIMEOUT` / `ERR_PATH_UNAVAILABLE` statt undefiniertem Zustand.
- Protokoll: **at-least-once** + **Idempotency-Key** auf SEND.

## v1-Nicht-Ziele

- Kein globales **Exactly-once** über das gesamte Fabric.
- Keine automatische **dynamische Re-Sharding**-Politik in v1.
- Kein vollständiges **WAN-Mesh** als Kernannahme.
- Keine normative Festlegung des konkreten TB-Treibers (exo/knut-spezifisch im Adapter).

## Plattform-Split

- **Semantik und Wire:** identisch für exo und knut.
- **Transport:** `TransportAdapter`-Implementierung pro Laufzeit (siehe `docs/04_ADAPTERS_EXO_KNUT.md`).
