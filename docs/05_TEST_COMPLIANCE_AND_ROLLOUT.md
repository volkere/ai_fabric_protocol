# Compliance-Tests, Lasttests, Rollout

## Automatisierte Tests (Rust)

```bash
cd ki-fabric-protocol
cargo test
```

Abdeckung in diesem Crate:

- Header: CRC, Version, `header_len`
- HELLO / NEGOTIATE Roundtrip
- Wire-Frame Länge vs. `payload_len`
- PathSelector + `path_policy`-Konsistenz
- Hysterese Überlast-Streak
- Stream-Pfad-Wechsel-Limiter
- Session `seq` / Idempotency-Cache

## Golden Frames

- Erweiterbar unter `tests/golden/` (optional): gespeicherte Hex-Dumps von Referenz-Frames für Parser-Regression.

## Fuzzing (optional)

- Ziel: `decode_frame` + `FrameHeaderV1::decode` mit zufälligen Bytes.
- Tooling: `cargo fuzz` mit eigenem `fuzz_targets/` (nicht im Minimal-Crate enthalten — lokal hinzufügen).

## Lasttests (Betrieb)

- Muster: kurze Prompt/Response, langer Token-Stream, Burst, Hybrid TB+Remote parallel.
- Abbruch: p95/p99 aus SLO oder Retry-Sturm → Policy tunen.

## Rollout

1. **Shadow-Mode:** Parser/Logger parallel, kein Traffic-Ownership.
2. **Canary:** pro `workloadClass` schrittweise.
3. **Feature-Flags:** Kompression, Batching, Stream-Priorität separat aktivieren.

## CI (GitHub Actions)

- Workflow-Datei im Repo-Root: `.github/workflows/ki-fabric-protocol.yml` (nur bei Änderungen unter `ki-fabric-protocol/`).
