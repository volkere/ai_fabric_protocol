# grafana-monitoring für ki-fabric-protokoll v1

grafana visualisiert daten aus **datenquellen**. für protokoll- und betriebsmetriken ist die übliche kombination:

**anwendung (exo/knut)** → **metriken im prometheus-format** (`/metrics`) → **prometheus** (scrapt periodisch) → **grafana** (datasource „prometheus“, dashboards & alerts).

logs (optional): **loki** + grafana; traces: **tempo** + grafana — hier fokus auf **metriken**.

---

## 1) was ihr instrumentieren solltet

metriken werden **nach dem dekodieren** von `FrameHeaderV1` / nach policy-entscheidungen gesetzt (nicht zwingend pro raw-byte).

### zähler (counters, monoton steigend)

| metrik | labels (beispiel) | bedeutung |
|--------|-------------------|-----------|
| `fabric_frames_total` | `msg_type`, `path` | empfangene/verarbeitete frames |
| `fabric_bytes_total` | `direction`, `path` | payload-bytes send/recv |
| `fabric_nack_total` | `error_code`, `path` | nacks nach fehlercode |
| `fabric_path_switch_total` | `reason` | pfadwechsel (`SelectionReason` / path_switch) |
| `fabric_retry_total` | `attempt`, `path` | retries (gleicher pfad vs. wechsel) |

`path`: `tb_local` | `remote_tcp` (entspricht `selectedPath`).

### gauges (momentanwert)

| metrik | labels | bedeutung |
|--------|--------|-----------|
| `fabric_credits_bytes` | `stream_id`, `peer` | aktuelles sende-fenster (aus credit_update) |
| `fabric_inflight_streams` | `peer` | aktive streams |
| `fabric_tb_p95_queue_delay_ms` | `peer` | tb-metrik (heartbeat/agent) |
| `fabric_remote_p99_rtt_ms` | `peer` | remote-metrik |

### histogramme (latenz)

| metrik | buckets | bedeutung |
|--------|---------|-----------|
| `fabric_request_duration_seconds` | `le` | end-to-end pro request/stream (workload-sinnvoll) |
| `fabric_frame_process_seconds` | `msg_type` | parser/handler-zeit (optional) |

histogramme ermöglichen in grafana **heatmaps** und **p95/p99** über `histogram_quantile`.

---

## 2) prometheus: scrape-konfiguration (skizze)

jeder prozess, der das protokoll spricht, exponiert z. b. `http://<host>:9090/metrics` (port frei wählen).

```yaml
scrape_configs:
  - job_name: ki-fabric
    scrape_interval: 15s
    static_configs:
      - targets:
          - fabric-node-1:9090
          - fabric-node-2:9090
```

bei kubernetes: `PodMonitor` / `ServiceMonitor` (operator) statt `static_configs`.

---

## 3) grafana: typische panels

1. **zeitreihe:** `rate(fabric_frames_total[5m])` nach `msg_type`, `path`.
2. **stat / gauge:** aktuelle `fabric_credits_bytes` (backpressure sichtbar).
3. **tabelle:** top `error_code` aus `rate(fabric_nack_total[1h])`.
4. **heatmap:** latenz aus `fabric_request_duration_seconds_bucket`.
5. **zeitreihe:** `rate(fabric_path_switch_total[5m])` nach `reason` — policy-stabilität.

### beispiel promql (p99 latenz, 5-min-fenster)

```promql
histogram_quantile(
  0.99,
  sum(rate(fabric_request_duration_seconds_bucket[5m])) by (le)
)
```

### beispiel alert (viele pfadwechsel)

```yaml
alert: FabricPathFlapping
expr: rate(fabric_path_switch_total[5m]) > 0.5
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
- [ ] grafana datasource + ordner „ki-fabric“
- [ ] dashboard importiert oder gebaut
- [ ] alerts an eure slo-schwellen (plan: tb/remote-trigger) gekoppelt
