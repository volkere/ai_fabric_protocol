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
- `grafana/dashboards/ai-fabric-protocol.json` — dashboard with rows for
  traffic, errors, paths, flow control and latency. panel thresholds match
  `alerts.yml` (nack ratio 2 %, path switches 0.2/s, credits 4,
  tb queue delay 20 ms, remote rtt p99 40 ms).
- `grafana/provisioning/` — datasource `Prometheus` (uid `prometheus`,
  `http://127.0.0.1:9090`) and a dashboard provider for the folder
  `ki-fabric`.

## start the stack

run each command in its own terminal, from the repository root:

```bash
# terminal 1: prometheus with this repo's config
prometheus \
  --config.file=./deploy/monitoring/prometheus.yml \
  --storage.tsdb.path=./deploy/monitoring/.tsdb \
  --web.listen-address=127.0.0.1:9090

# terminal 2: grafana with this repo's datasource and dashboard
AI_FABRIC_DASHBOARDS="$PWD/deploy/monitoring/grafana/dashboards" \
grafana server \
  --homepath /opt/homebrew/opt/grafana/share/grafana \
  cfg:default.paths.provisioning="$PWD/deploy/monitoring/grafana/provisioning" \
  cfg:default.paths.data="$PWD/deploy/monitoring/.grafana" \
  cfg:default.paths.logs="$PWD/deploy/monitoring/.grafana/log" \
  cfg:default.paths.plugins=/opt/homebrew/var/lib/grafana/plugins

# terminal 3: something that serves /metrics on 127.0.0.1:9100
cargo run --example loopback -- --serve-metrics
```

`AI_FABRIC_DASHBOARDS` must be absolute; grafana resolves relative provider
paths against its own working directory. `.tsdb/` and `.grafana/` are local
state and ignored by git.

if grafana already runs via `brew services` on port 3000, stop it first
(`brew services stop grafana`) or add `cfg:default.server.http_port=3001`.

open:

- prometheus ui: http://127.0.0.1:9090
- grafana ui:    http://127.0.0.1:3000  (first login: `admin` / `admin`)
- dashboard:     http://127.0.0.1:3000/d/ai-fabric-protocol

the loopback example only produces counters, so the traffic, error and path
panels fill in; credits, inflight streams, queue delay and the latency
histograms stay empty until a real adapter sets them. its counters stop
growing once the run is over, so rates drop to zero; the "gesamt" stat
panels keep the totals.

## import the dashboard by hand

to use an existing grafana instead of the provisioning above:

1. connections → data sources → add → prometheus, url
   `http://127.0.0.1:9090`, save & test.
2. dashboards → new → import → upload
   `grafana/dashboards/ai-fabric-protocol.json`.
3. pick the prometheus datasource in the `datenquelle` dropdown at the top.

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
