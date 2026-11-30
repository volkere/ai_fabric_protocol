# adapter-architektur: exo und knut

dieses crate ist die gemeinsame protokollbibliothek für exo und knut. es hat keine `main` und startet keine der beiden laufzeiten. `RuntimeId::Exo` und `RuntimeId::Knut` in `src/adapter.rs` sind markierungen für logs und build-varianten.

der adapter ist ein eigenes rust-binary neben der laufzeit. der exo- oder knut-adapter liegt in diesem repository nicht; `examples/loopback.rs` ist die lauffähige vorlage dafür. er bindet `ki-fabric-protocol` ein, übernimmt die schon offene verbindung und spricht die frames.

läuft exo als python-prozess, bleibt die `Cargo.toml` im adapter. exo übergibt dem adapter die bestehende leitung. knut folgt demselben muster, wenn die laufzeit selbst kein rust-crate einbindet.

## trennung

| schicht | verantwortung |
|---------|----------------|
| **protokollkern** (dieses crate) | header, wire-framing, semantik, pathselector, credits, retry-helfer |
| **`FabricTransport`** | bytes über tb-, uds- oder tcp+tls-kanal senden/empfangen |
| **`DualPathTransport`** | wählt anhand `SelectedPath` die konkrete instanz (`tb` vs. `remote`) |
| **fabriclinkmanager** | peer-id, hotplug, mtls; lebt in der integrationsschicht |
| **adapter-binary** | ruft das crate auf und hält `/metrics` |

## exo vs. knut

- beide implementieren `FabricTransport` für ihre jeweiligen os-/laufzeit-apis.
- `TransportKind` dient telemetrie und debug (`ThunderboltLocal` | `UdsLocal` | `RemoteTcpTls`).
- `RuntimeId::Exo` / `RuntimeId::Knut` sind nur markierungen für build-varianten oder logs.

## abhängigkeit

im adapter-projekt:

```toml
[dependencies]
ki-fabric-protocol = { git = "https://github.com/volkere/ai_fabric_protocol.git", branch = "main" }
```

der importname im rust-code ist `ki_fabric_protocol`.

## fabrictransport

`FabricTransport` hat drei methoden: `kind`, `send`, `recv`. `send` schreibt die fertigen frame-bytes auf den exo- oder knut-link. `recv` liest sie zurück. thunderbolt und remote tcp sind zwei typen. beide landen in `DualPathTransport { tb, remote }`.

```rust
use ki_fabric_protocol::{FabricTransport, TransportError, TransportKind};

struct ExoThunderbolt {
    // echte leitung der laufzeit
}

impl FabricTransport for ExoThunderbolt {
    fn kind(&self) -> TransportKind {
        TransportKind::ThunderboltLocal
    }

    fn send(&mut self, bytes: &[u8]) -> Result<(), TransportError> {
        // bytes auf den thunderbolt-link schreiben
        Ok(())
    }

    fn recv(&mut self, buf: &mut [u8]) -> Result<usize, TransportError> {
        // vom link lesen und die anzahl bytes zurückgeben
        Ok(0)
    }
}
```

für den tcp-pfad gilt derselbe rumpf mit `TransportKind::RemoteTcpTls`.

`DualPathTransport::send_on` schaltet nur `SelectedPath::TbLocal` und `SelectedPath::RemoteTcp`. `TransportKind::UdsLocal` bleibt ein optionaler eigener kanal auf demselben host und ist kein dritter `SelectedPath`.

## fabriclinkmanager (plan §4.1)

gehört in die integrationsschicht (nicht in diesem crate): port-/peer-mapping, hotplug → stabile peer-id, dann verbindungsaufbau mit mtls und anschließendem hello/negotiate.

frames entstehen erst nach diesem schritt. die protokollbytes authentifizieren peers nicht. vor produktivverkehr muss `SecurityChecklist::production_ready()` wahr sein: mtls, peer-bindung, replay-fenster, rate-limit, key-rotation.

## handshake und datenpfad

die reihenfolge steht in `docs/02_PROTOCOL_SEMANTICS.md`. der adapter treibt `SessionPhase`:

1. `HELLO`
2. `NEGOTIATE`
3. optional `LINK_PROBE`
4. daten (`SEND` / `ACK` / `NACK` / `CREDIT_UPDATE`)

ausgehend kodiert der adapter mit `encode_frame` und sendet über `send_on`. eingehend schiebt er jedes `recv`-stück in einen `FrameReader` pro pfad (start mit `DEFAULT_MAX_TOTAL_FRAME`, nach `NEGOTIATE` `set_max_total(max_frame)`). liefert der reader einen fehler, ist die rahmung verloren und die verbindung wird geschlossen. jeden fertigen header prüft `validate_v1`; bei einem fehler geht ein `NACK` mit `error_code()` zurück. danach verteilt `msg_type` die nachricht.

pro stream prüft `InboundStreamState` die `seq`, auch über den überlauf von `u32::MAX` auf 0. bei `CANCEL` oder stream-ende gibt `close_stream` den eintrag frei. `IdempotencyCache` erkennt doppelte sends unter den letzten `max_entries` keys. credits für thunderbolt und remote bleiben getrennt, damit ein langsamer tcp-link die tb-queue nicht bremst.

`HysteresisState::tick` nimmt die gemessenen fenster. daraus entsteht `EffectivePaths`. `select_path_with_reason` setzt `header.selected_path`. bei einem wechsel sendet der adapter `PATH_SWITCH_NOTICE`. wiederholungen laufen über `PathAwareRetry`: erst derselbe pfad, dann der andere (`path_for_retry`).

## starten

in diesem repository prüft `cargo test` header, frames und pfadwahl im speicher. das öffnet keinen port.

`examples/loopback.rs` ist die lauffähige vorlage: zwei knoten in einem prozess, thunderbolt als kanal im speicher, remote als tcp auf `127.0.0.1` ohne tls. es zeigt handshake, `SEND` / `ACK`, einen erkannten retry und den wechsel auf `remote_tcp` mit `PATH_SWITCH_NOTICE`.

```bash
cargo run --example loopback
cargo run --example loopback -- --serve-metrics
```

für exo oder knut werden die beiden transporte durch die links der laufzeit ersetzt; die frame-verarbeitung bleibt. der echte adapter startet, wenn das binary gebaut ist und diese drei dinge tut:

1. `ki-fabric-protocol` steht in seiner `Cargo.toml`.
2. `FabricTransport` schreibt und liest auf dem link der laufzeit.
3. zwei knoten tauschen `HELLO` aus.

reihenfolge im betrieb: zuerst die laufzeit, damit die leitungen stehen, danach der adapter.

## metriken

zähler setzt der adapter nach `decode_frame`, `select_path_with_reason`, `NACK`, retry und `CreditWindow`. er bietet `GET /metrics` auf port `9100` an. namen und label-werte kommen aus `ki_fabric_protocol::metrics` (`metrics::FRAMES_TOTAL`, `metrics::path_label`, …); sie stimmen mit der scrape-config, den alerts in `deploy/monitoring/` und dem katalog in `docs/06_GRAFANA_PROMETHEUS.md` überein. `stream_id` bleibt aus den labels draußen.

prometheus und grafana starten wie in `deploy/monitoring/README.md`. der job `ai-fabric-protocol` findet traffic, sobald ein adapter oder `cargo run --example loopback -- --serve-metrics` auf port `9100` antwortet. sichtprüfung:

```promql
sum by (path) (rate(ai_fabric_frames_total[1m]))
```

## rollout

wie in `docs/05_TEST_COMPLIANCE_AND_ROLLOUT.md`: zuerst shadow (parser und log, die laufzeit behält den versand), danach canary pro `WorkloadClass`.
