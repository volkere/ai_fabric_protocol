# compliance-tests, lasttests, rollout

## automatisierte tests (rust)

```bash
cargo test --all-targets
cargo run --example loopback
```

abdeckung in diesem crate:

- header: crc, version, `header_len`, strikte v1-prüfung (`validate_v1`)
- hello / negotiate roundtrip
- wire-frame länge vs. `payload_len`, `total_len` unter headergröße, überlauf von `payload_len`
- `FrameReader`: teil-lesungen, mehrere frames pro stück, obergrenze vor eintreffen der payload
- pathselector + `path_policy`-konsistenz
- hysterese überlast-streak
- stream-pfad-wechsel-limiter
- session `seq` inkl. überlauf, `close_stream`, idempotency-cache mit fifo-verdrängung
- referenz-adapter (`examples/loopback.rs`) end-to-end über speicher-kanal und tcp

## golden frames

- erweiterbar unter `tests/golden/` (optional): gespeicherte hex-dumps von referenz-frames für parser-regression.

## robustheit und fuzzing

- `tests/robustness.rs` läuft auf stable in jeder ci: zufällige und mutierte bytes durch alle decoder und den `FrameReader`, deterministisch über einen festen seed. jeder panic lässt den test fehlschlagen.
- ein abdeckungsgesteuertes ziel mit `cargo fuzz` (nightly) bleibt optional und ist nicht im repository.

## lasttests (betrieb)

- muster: kurze prompt/response, langer token-stream, burst, hybrid tb+remote parallel.
- abbruch: p95/p99 aus slo oder retry-sturm → policy tunen.

## rollout

1. **shadow-mode:** parser/logger parallel, kein traffic-ownership.
2. **canary:** pro `workloadClass` schrittweise.
3. **feature-flags:** kompression, batching, stream-priorität separat aktivieren.

## ci (github actions)

- workflow-datei: `.github/workflows/ci.yml`, bei push und pull requests auf `main` / `master`.
- schritte: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, `cargo run --example loopback`.
