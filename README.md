# ki-fabric-protocol

Rust-Referenzimplementierung des **KI-Fabric Übertragungsprotokolls v1** (Wire-Framing, Header, PathSelector, Credits, Retry-Helfer, Adapter-Traits). Die normative Plan-Datei `../ki-fabric-protokollvorgehen_510ae629.plan.md` wird von diesem Crate **nicht** geändert; ergänzende Texte liegen unter **`docs/`**.

## Dokumentation (`docs/`)

| Datei | Inhalt |
|--------|--------|
| `01_SLO_AND_SCOPE.md` | SLOs, TB vs. Remote, v1-Nicht-Ziele |
| `02_PROTOCOL_SEMANTICS.md` | Nachrichtenklassen, Handshake, Delivery |
| `03_WIRE_FORMAT_AND_COMPAT.md` | Längen-Präfix, Kompatibilität |
| `04_ADAPTERS_EXO_KNUT.md` | exo/knut, `FabricTransport`, Dual-Path |
| `05_TEST_COMPLIANCE_AND_ROLLOUT.md` | Tests, Fuzz-Hinweis, Shadow/Canary |
| `06_GRAFANA_PROMETHEUS.md` | Grafana: Prometheus-Metriken, Panels, Alerts |

## Module (Rust)

- `wire` — `encode_frame` / `decode_frame` (Präfix `u32` + 32-Byte-Header + Payload)
- `frame` — `FrameHeaderV1`, HELLO / NEGOTIATE / SEND-Präfix
- `path_selector`, `path_policy` — Routing + `SelectionReason`
- `flow_control` — `CreditWindow`, adaptives Batching
- `retry` — pfadbezogene Retry-Stufen
- `session` — `seq`-Resume, `IdempotencyCache`
- `adapter` — Transport-Traits
- `security` — Produktions-Checkliste (mTLS etc.)
- `semantic` — `SessionPhase`, Feature-Bits

## Bauen und testen

```bash
cd ki-fabric-protocol
cargo test
```

Benötigt installiertes [Rust](https://rustup.rs/) (`cargo`/`rustc`).

## CI

GitHub Actions: [`.github/workflows/ci.yml`](.github/workflows/ci.yml) (läuft bei Push/PR auf `main`/`master`).
