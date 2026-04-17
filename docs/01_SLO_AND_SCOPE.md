# slos und v1-nicht-ziele (exo + knut)

## topologie-annahme

- primär: **thunderbolt-4/5-mesh** (3–8 nodes), statisches peer-set.
- ergänzend: **remote-nodes** über **tcp+tls** (v1).

## slo-ziele (startwerte, zu messen und zu tunen)

### tb-lokalpfad (`tbLocal`)

| metrik | ziel (v1-entwurf) |
|--------|-------------------|
| p50 einweg-latenz control | &lt; 0,5 ms (pro hop, zielgröße) |
| p95 latenz interaktive nachricht | &lt; 2 ms queue-delay-schwelle für überlast-erkennung |
| jitter (p99) | niedrig; ausreißer triggern pfadwechsel-policy |
| durchsatz data-plane | maximal hardware/os nahe zero-copy |
| verfügbarkeit | hotplug/flap: kontrollierter failover, kein retry-sturm |

### remote-pfad (`remoteTcp`)

| metrik | ziel (v1-entwurf) |
|--------|-------------------|
| p99 rtt | degradation wenn **&gt; 40 ms** (policy) |
| retransmit-anteil | degradation wenn **&gt; 2 %** |
| tail-latenz | bewusst lockerer als tb; priorität **robustheit** |

### gemeinsam

- fehlerrate: nach retry-budget `ERR_TIMEOUT` / `ERR_PATH_UNAVAILABLE` statt undefiniertem zustand.
- protokoll: **at-least-once** + **idempotency-key** auf send.

## v1-nicht-ziele

- kein globales **exactly-once** über das gesamte fabric.
- keine automatische **dynamische re-sharding**-politik in v1.
- kein vollständiges **wan-mesh** als kernannahme.
- keine normative festlegung des konkreten tb-treibers (exo/knut-spezifisch im adapter).

## plattform-split

- **semantik und wire:** identisch für exo und knut.
- **transport:** `TransportAdapter`-implementierung pro laufzeit (siehe `docs/04_ADAPTERS_EXO_KNUT.md`).
