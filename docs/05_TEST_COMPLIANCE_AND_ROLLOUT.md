# compliance-tests, lasttests, rollout

## automatisierte tests (rust)

```bash
cd ki-fabric-protocol
cargo test
```

abdeckung in diesem crate:

- header: crc, version, `header_len`
- hello / negotiate roundtrip
- wire-frame länge vs. `payload_len`
- pathselector + `path_policy`-konsistenz
- hysterese überlast-streak
- stream-pfad-wechsel-limiter
- session `seq` / idempotency-cache

## golden frames

- erweiterbar unter `tests/golden/` (optional): gespeicherte hex-dumps von referenz-frames für parser-regression.

## fuzzing (optional)

- ziel: `decode_frame` + `FrameHeaderV1::decode` mit zufälligen bytes.
- tooling: `cargo fuzz` mit eigenem `fuzz_targets/` (nicht im minimal-crate enthalten — lokal hinzufügen).

## lasttests (betrieb)

- muster: kurze prompt/response, langer token-stream, burst, hybrid tb+remote parallel.
- abbruch: p95/p99 aus slo oder retry-sturm → policy tunen.

## rollout

1. **shadow-mode:** parser/logger parallel, kein traffic-ownership.
2. **canary:** pro `workloadClass` schrittweise.
3. **feature-flags:** kompression, batching, stream-priorität separat aktivieren.

## ci (github actions)

- workflow-datei im repo-root: `.github/workflows/ki-fabric-protocol.yml` (nur bei änderungen unter `ki-fabric-protocol/`).
