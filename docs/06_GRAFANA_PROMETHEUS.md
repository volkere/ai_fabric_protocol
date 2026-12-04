# grafana-monitoring für ki-fabric-protokoll v1

grafana visualisiert daten aus **datenquellen**. für protokoll- und betriebsmetriken ist die übliche kombination:

**anwendung (exo/knut)** → **metriken im prometheus-format** (`/metrics`) → **prometheus** (scrapt periodisch) → **grafana** (datasource „prometheus“, dashboards & alerts).

logs (optional): **loki** + grafana; traces: **tempo** + grafana — hier fokus auf **metriken**.

---

## 1) was ihr instrumentieren solltet

metriken werden **nach dem dekodieren** von `FrameHeaderV1` / nach policy-entscheidungen gesetzt (nicht zwingend pro raw-byte).

die namen sind im crate als konstanten festgelegt (`ki_fabric_protocol::metrics`) und stimmen mit `deploy/monitoring/prometheus.yml` und `deploy/monitoring/alerts.yml` überein. label-werte liefern `metrics::msg_type_label`, `path_label`, `error_code_label`, `selection_reason_label` und `workload_class_label`.

### zähler (counters, monoton steigend)

| metrik | labels (beispiel) | bedeutung |
|--------|-------------------|-----------|
| `ai_fabric_frames_total` | `msg_type`, `path` | empfangene/verarbeitete frames |
| `ai_fabric_bytes_total` | `direction`, `path` | payload-bytes `tx`/`rx` |
| `ai_fabric_nack_total` | `error_code`, `path` | nacks nach fehlercode (`ERR_AUTH_FAILED`, …) |
| `ai_fabric_path_switch_total` | `reason` | pfadwechsel (`SelectionReason`) |
| `ai_fabric_retry_total` | `attempt`, `path` | retries (gleicher pfad vs. wechsel) |
| `ai_fabric_duplicate_send_total` | `path` | `SEND` mit bereits gesehenem idempotency-key |

`path`: `tb_local` | `remote_tcp` (entspricht `selectedPath`).

### gauges (momentanwert)

| metrik | labels | bedeutung |
|--------|--------|-----------|
| `ai_fabric_credits_remaining` | `peer` | aktuelles sende-fenster (aus credit_update) |
| `ai_fabric_inflight_streams` | `peer` | aktive streams |
| `ai_fabric_tb_p95_queue_delay_ms` | `peer` | tb-metrik (heartbeat/agent) |

### histogramme (latenz)

| metrik | labels | bedeutung |
|--------|--------|-----------|
| `ai_fabric_remote_rtt_ms` | `peer`, `le` | remote-rtt; alerts nutzen p99 über `histogram_quantile` |
| `ai_fabric_stream_latency_ms` | `workload_class`, `le` | end-to-end pro request/stream |

histogramme ermöglichen in grafana **heatmaps** und **p95/p99** über `histogram_quantile`.

`examples/loopback.rs` zeigt die zähler im textformat: `cargo run --example loopback -- --serve-metrics` liefert `/metrics` auf `127.0.0.1:9100`, dem ziel der scrape-config in `deploy/monitoring/`.

---

## 2) prometheus: scrape-konfiguration (skizze)

jeder prozess, der das protokoll spricht, exponiert `/metrics`; `deploy/monitoring/prometheus.yml` erwartet port `9100`.

```yaml
scrape_configs:
  - job_name: ai-fabric-protocol
    scrape_interval: 15s
    static_configs:
      - targets:
          - fabric-node-1:9100
          - fabric-node-2:9100
```

bei kubernetes: `PodMonitor` / `ServiceMonitor` (operator) statt `static_configs`.

---

## 3) grafana: typische panels

das fertige dashboard liegt in `deploy/monitoring/grafana/dashboards/ai-fabric-protocol.json` (uid `ai-fabric-protocol`, ordner „ki-fabric“). es enthält die panels unten, filtert nach `node` und `path` und zeichnet die schwellen aus `deploy/monitoring/alerts.yml` als linien ein. grafana lädt es beim start über `deploy/monitoring/grafana/provisioning/`; startbefehl und manueller import stehen in `deploy/monitoring/README.md`.

1. **zeitreihe:** `rate(ai_fabric_frames_total[5m])` nach `msg_type`, `path`.
2. **stat / gauge:** aktuelle `ai_fabric_credits_remaining` (backpressure sichtbar).
3. **tabelle:** top `error_code` aus `rate(ai_fabric_nack_total[1h])`.
4. **heatmap:** latenz aus `ai_fabric_stream_latency_ms_bucket`.
5. **zeitreihe:** `rate(ai_fabric_path_switch_total[5m])` nach `reason` — policy-stabilität.

### beispiel promql (p99 latenz, 5-min-fenster)

```promql
histogram_quantile(
  0.99,
  sum(rate(ai_fabric_stream_latency_ms_bucket[5m])) by (le)
)
```

### beispiel alert (viele pfadwechsel)

```yaml
alert: FabricPathFlapping
expr: rate(ai_fabric_path_switch_total[5m]) > 0.5
for: 10m
labels:
  severity: warning
annotations:
  summary: Hohe Pfadwechselrate im Fabric
```

(schwelle an eure tick-intervalle anpassen.)

---

## 4) rust-integration (exo/knut)

- beliebt: crate **`prometheus`** mit `Registry` + `Encoder` für `/metrics`-http-handler, oder **`metrics`** + **`metrics-exporter-prometheus`**.
- zähler bei: erfolgreichem `decode_frame`, nach `select_path_with_reason`, bei `NACK`, bei retry, bei `CreditWindow`-update.

die referenz-typen (`SelectionReason`, `ErrorCode`, `MsgType`) im crate können als **label-werte** (stringifiziert) dienen — kardinalität beachten: `stream_id` **nicht** als unbounded label verwenden; eher aggregiert oder in logs.

---

## 5) logs vs. metriken

- **grafana loki:** eine zeile pro `PATH_SWITCH_NOTICE` mit `reason`, `stream_id`, `peer` — gut für post-mortem.
- **grafana:** metriken für trends und alerts; logs für details.

---

## 6) checkliste

- [ ] `/metrics` pro node erreichbar (firewall)
- [ ] prometheus scrape + retention
- [ ] grafana datasource + ordner „ki-fabric“ (per provisioning aus `deploy/monitoring/grafana/provisioning/`)
- [ ] dashboard `ai-fabric-protocol` geladen (provisioning oder import der json-datei)
- [ ] alerts an eure slo-schwellen (plan: tb/remote-trigger) gekoppelt
