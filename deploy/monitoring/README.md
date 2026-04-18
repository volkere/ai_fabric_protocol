# monitoring stack for the ai fabric protocol

minimal local setup for grafana + prometheus on macos (homebrew).

## prerequisites

```bash
brew install grafana prometheus
```

## files in this folder

- `prometheus.yml` — scrape config with a job `ai-fabric-protocol` pointing
  at one or more `/metrics` endpoints (default: `127.0.0.1:9100`).
- `alerts.yml` — starter alerting rules matching the slos in the plan
  (tb queue delay, remote rtt, nack ratio, path-switch storms, credits,
  auth failures). not loaded by default — uncomment `rule_files` in
  `prometheus.yml`.

## start the stack

in two terminals (or via `brew services`):

```bash
# terminal 1: prometheus with this repo's config
prometheus \
  --config.file=./deploy/monitoring/prometheus.yml \
  --storage.tsdb.path=./deploy/monitoring/.tsdb \
  --web.listen-address=127.0.0.1:9090

# terminal 2: grafana
brew services start grafana
```

open:

- prometheus ui: http://127.0.0.1:9090
- grafana ui:    http://127.0.0.1:3000  (first login: `admin` / `admin`)

## wire grafana to prometheus

1. in grafana: connections → data sources → add → prometheus.
2. url: `http://127.0.0.1:9090`.
3. save & test.
4. import panels using the promql examples from
   [`../../docs/06_GRAFANA_PROMETHEUS.md`](../../docs/06_GRAFANA_PROMETHEUS.md).

## adjust targets

edit the `ai-fabric-protocol` job in `prometheus.yml`:

- add one static target per node running the exo/knut sidecar or the
  built-in `/metrics` handler.
- set `peer_class` label to `tb_only`, `remote_only`, or `hybrid`
  (mirrors the protocol enum).

for dynamic fleets, prefer `file_sd_configs` (stub left in the file).

## promql quick checks

```promql
# frames per second per path class
sum by (path) (rate(ai_fabric_frames_total[1m]))

# p95 stream latency per workload class
histogram_quantile(
  0.95,
  sum by (le, workload_class) (rate(ai_fabric_stream_latency_ms_bucket[5m]))
)

# nack ratio by error_code
sum by (error_code) (rate(ai_fabric_nack_total[5m]))
  / clamp_min(sum(rate(ai_fabric_frames_total[5m])), 1)
```

## notes on cardinality

- do **not** use `stream_id` as a prometheus label — unbounded cardinality.
- keep labels to: `node`, `path`, `peer_class`, `workload_class`,
  `msg_type`, `error_code`, `reason`.
- for per-stream details, emit structured logs to loki instead.
