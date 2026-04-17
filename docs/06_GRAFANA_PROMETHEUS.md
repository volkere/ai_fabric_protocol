# Grafana-Monitoring für KI-Fabric-Protokoll v1

Grafana visualisiert Daten aus **Datenquellen**. Für Protokoll- und Betriebsmetriken ist die übliche Kombination:

**Anwendung (exo/knut)** → **Metriken im Prometheus-Format** (`/metrics`) → **Prometheus** (scrapt periodisch) → **Grafana** (Datasource „Prometheus“, Dashboards & Alerts).

Logs (optional): **Loki** + Grafana; Traces: **Tempo** + Grafana — hier Fokus auf **Metriken**.

---

## 1) Was ihr instrumentieren solltet

Metriken werden **nach dem Dekodieren** von `FrameHeaderV1` / nach Policy-Entscheidungen gesetzt (nicht zwingend pro Raw-Byte).

### Zähler (Counters, monoton steigend)

| Metrik | Labels (Beispiel) | Bedeutung |
|--------|-------------------|-----------|
| `fabric_frames_total` | `msg_type`, `path` | Empfangene/verarbeitete Frames |
| `fabric_bytes_total` | `direction`, `path` | Payload-Bytes send/recv |
| `fabric_nack_total` | `error_code`, `path` | NACKs nach Fehlercode |
| `fabric_path_switch_total` | `reason` | Pfadwechsel (`SelectionReason` / PATH_SWITCH) |
| `fabric_retry_total` | `attempt`, `path` | Retries (gleicher Pfad vs. Wechsel) |

`path`: `tb_local` | `remote_tcp` (entspricht `selectedPath`).

### Gauges (Momentanwert)

| Metrik | Labels | Bedeutung |
|--------|--------|-----------|
| `fabric_credits_bytes` | `stream_id`, `peer` | Aktuelles Sende-Fenster (aus CREDIT_UPDATE) |
| `fabric_inflight_streams` | `peer` | Aktive Streams |
| `fabric_tb_p95_queue_delay_ms` | `peer` | TB-Metrik (Heartbeat/Agent) |
| `fabric_remote_p99_rtt_ms` | `peer` | Remote-Metrik |

### Histogramme (Latenz)

| Metrik | Buckets | Bedeutung |
|--------|---------|-----------|
| `fabric_request_duration_seconds` | `le` | End-to-End pro Request/Stream (Workload-sinnvoll) |
| `fabric_frame_process_seconds` | `msg_type` | Parser/Handler-Zeit (optional) |

Histogramme ermöglichen in Grafana **Heatmaps** und **p95/p99** über `histogram_quantile`.

---

## 2) Prometheus: Scrape-Konfiguration (Skizze)

Jeder Prozess, der das Protokoll spricht, exponiert z. B. `http://<host>:9090/metrics` (Port frei wählen).

```yaml
scrape_configs:
  - job_name: ki-fabric
    scrape_interval: 15s
    static_configs:
      - targets:
          - fabric-node-1:9090
          - fabric-node-2:9090
```

Bei Kubernetes: `PodMonitor` / `ServiceMonitor` (Operator) statt `static_configs`.

---

## 3) Grafana: typische Panels

1. **Zeitreihe:** `rate(fabric_frames_total[5m])` nach `msg_type`, `path`.
2. **Stat / Gauge:** aktuelle `fabric_credits_bytes` (Backpressure sichtbar).
3. **Tabelle:** Top `error_code` aus `rate(fabric_nack_total[1h])`.
4. **Heatmap:** Latenz aus `fabric_request_duration_seconds_bucket`.
5. **Zeitreihe:** `rate(fabric_path_switch_total[5m])` nach `reason` — Policy-Stabilität.

### Beispiel PromQL (p99 Latenz, 5-Min-Fenster)

```promql
histogram_quantile(
  0.99,
  sum(rate(fabric_request_duration_seconds_bucket[5m])) by (le)
)
```

### Beispiel Alert (viele Pfadwechsel)

```yaml
alert: FabricPathFlapping
expr: rate(fabric_path_switch_total[5m]) > 0.5
for: 10m
labels:
  severity: warning
annotations:
  summary: Hohe Pfadwechselrate im Fabric
```

(Schwelle an eure Tick-Intervalle anpassen.)

---

## 4) Rust-Integration (exo/knut)

- Beliebt: Crate **`prometheus`** mit `Registry` + `Encoder` für `/metrics`-HTTP-Handler, oder **`metrics`** + **`metrics-exporter-prometheus`**.
- Zähler bei: erfolgreichem `decode_frame`, nach `select_path_with_reason`, bei `NACK`, bei Retry, bei `CreditWindow`-Update.

Die Referenz-Typen (`SelectionReason`, `ErrorCode`, `MsgType`) im Crate können als **Label-Werte** (stringifiziert) dienen — Kardinalität beachten: `stream_id` **nicht** als unbounded Label verwenden; eher aggregiert oder in Logs.

---

## 5) Logs vs. Metriken

- **Grafana Loki:** eine Zeile pro `PATH_SWITCH_NOTICE` mit `reason`, `stream_id`, `peer` — gut für Post-Mortem.
- **Grafana:** Metriken für Trends und Alerts; Logs für Details.

---

## 6) Checkliste

- [ ] `/metrics` pro Node erreichbar (Firewall)
- [ ] Prometheus scrape + Retention
- [ ] Grafana Datasource + Ordner „KI-Fabric“
- [ ] Dashboard importiert oder gebaut
- [ ] Alerts an eure SLO-Schwellen (Plan: TB/Remote-Trigger) gekoppelt
