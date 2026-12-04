# ai fabric protocol

rust crate: `ki-fabric-protocol` (package/import name; github repo: [`ai_fabric_protocol`](https://github.com/volkere/ai_fabric_protocol)).

typography: in this readme and in `docs/*.md`, running text is lowercase outside fenced code blocks and outside `` `inline code` ``; rust source and `cargo.toml` use normal conventions.

reference implementation (rust) of a version 1 wire protocol for a small ai fabric cluster: a thunderbolt 4/5 mesh as the primary low-latency path, with optional remote peers over tcp/tls. the design targets exo and knut runtimes sharing the same semantics while using pluggable transports.

> repository: [github.com/volkere/ai_fabric_protocol](https://github.com/volkere/ai_fabric_protocol)  
> this crate is published from that repo; the human-readable design notes that inspired it may live alongside your internal planning docs.

---

## table of contents

1. [goals and non-goals](#goals-and-non-goals)  
2. [what this crate provides](#what-this-crate-provides)  
3. [architecture](#architecture)  
4. [wire format (summary)](#wire-format-summary)  
5. [crate layout](#crate-layout)  
6. [quick start](#quick-start)  
7. [integration guide](#integration-guide)  
8. [foundation models](#foundation-models)  
9. [mcp server](#mcp-server)  
10. [security](#security)  
11. [observability (grafana / prometheus)](#observability-grafana--prometheus)  
12. [documentation in `docs/`](#documentation-in-docs)  
13. [compatibility and versioning](#compatibility-and-versioning)  
14. [ci](#ci)  
15. [license](#license)

---

## goals and non-goals

### goals (v1)

- shared semantics for exo and knut: same header, message types, and path-selection rules.
- extended tb5 protocol ethernet framework for apple based clustering 
- low latency / high throughput on the tb path; robustness on the remote path.
- hybrid routing: `workloadClass` drives defaults; health + hysteresis drive failovers.
- at-least-once delivery with idempotency keys and per-stream sequence windows.
- credit-based flow-control primitives and path-aware retry helpers.
- operational clarity: explicit path decisions (`SelectionReason`) for telemetry and audits.

### non-goals (v1)

- no global exactly-once guarantee across the whole fabric.
- no automatic dynamic re-sharding policy.
- no built-in tls stack or thunderbolt driver — those belong in your integration layer.
- no full link_probe payload or compression/crypto implementations — only hooks and docs.

---

## what this crate provides

| layer | responsibility |
|--------|----------------|
| constants | `MsgType`, `WorkloadClass`, `SelectedPath`, `PeerClass`, `ErrorCode`, header flags |
| frame | fixed 32-byte le header with crc32 over the first 28 bytes; `validate_v1` for strict enum / `reserved` checks; minimal hello, negotiate, send idempotency prefix |
| wire | length-prefixed frames: `u32 total_len` + header + payload, with consistency checks; `FrameReader` reassembles frames from partial stream reads |
| path selection | `select_path` + hysteresis from window metrics; `select_path_with_reason` for observability |
| flow control | `CreditWindow` encoding; adaptive batching heuristic |
| reliability | `InboundStreamState` (serial-number `seq` comparison, `close_stream`); `IdempotencyCache` (fifo eviction of the oldest key); `PathAwareRetry` |
| adapters | `FabricTransport` trait + `DualPathTransport` multiplexer |
| metrics | prometheus metric names and label values shared with `deploy/monitoring/` |
| security | `SecurityChecklist` for production gates (mtls, binding, replay window, etc.) |
| semantics | `SessionPhase` handshake sketch; `feature_bits` for capability flags |

---

## architecture

![architecture: application, protocol core, thunderbolt, uds, remote tcp](docs/architecture.jpg)



path selection chooses between `tbLocal` and `remoteTcp` based on `WorkloadClass`, link availability, overload/unstable signals, and hysteresis (see `path_selector` and `path_policy`).

---

## wire format (summary)

1. prefix: `total_len: u32` (little-endian) = `32 + payload_len`.
2. header: 32 bytes — see `FrameHeaderV1` in `src/frame.rs` (fields: `version`, `msgType`, `flags`, `streamId`, `seq`, `ackSeq`, `workloadClass`, `selectedPath`, `errorCode`, `payloadLen`, `headerCrc32`, …).
3. payload: `payload_len` bytes; interpretation depends on `msgType`.

`encode_frame` / `decode_frame` enforce agreement between `total_len` and `header.payload_len` and reject a `total_len` smaller than the header. on a byte stream, feed `recv` chunks into `FrameReader`; it checks `total_len` against the negotiated maximum before the payload arrives. `FrameHeaderV1::validate_v1` rejects unknown enum values and non-zero `reserved`, and maps each case to the `ErrorCode` for the `NACK`. see `docs/03_WIRE_FORMAT_AND_COMPAT.md` for compatibility rules.

---

## crate layout

| module | description |
|--------|-------------|
| `constants` | wire enums and flag bits |
| `frame` | header and small structured payloads |
| `wire` | framing envelope |
| `path_selector` | core routing + hysteresis state machine |
| `path_policy` | `SelectionReason` and `select_path_with_reason` |
| `flow_control` | credits + adaptive batch sizing helper |
| `retry` | retry attempt ordering vs. path |
| `session` | ack progression + idempotency cache |
| `adapter` | transport abstraction |
| `metrics` | prometheus names (`ai_fabric_*`) and label helpers |
| `security` | production checklist struct |
| `semantic` | handshake phase helper + feature bits |

public re-exports are listed in `src/lib.rs`.

---

## quick start

### requirements

- [rust](https://rustup.rs/) (stable), `cargo`.

### clone and test

```bash
git clone https://github.com/volkere/ai_fabric_protocol.git
cd ai_fabric_protocol
cargo test
```

### reference adapter

`examples/loopback.rs` runs two nodes in one process. the thunderbolt path is an in-memory channel, the remote path is real tcp on `127.0.0.1` (no tls). it walks through `HELLO` → `NEGOTIATE` → `SEND` / `ACK`, a retried `SEND` that the receiver recognises as a duplicate, and a switch to `remote_tcp` with `PATH_SWITCH_NOTICE` once the tb link turns unstable.

```bash
cargo run --example loopback
cargo run --example loopback -- --serve-metrics   # keeps /metrics on 127.0.0.1:9100 for deploy/monitoring/
```

use it as the template for an exo or knut adapter: replace the two transports with the runtime’s links and keep the frame handling.

### use as a dependency

in your `Cargo.toml` (path, git, or crates.io once published):

```toml
[dependencies]
ki-fabric-protocol = { git = "https://github.com/volkere/ai_fabric_protocol.git", branch = "main" }
```

example (conceptual):

```rust
use ki_fabric_protocol::{
    decode_frame, encode_frame, FrameHeaderV1, MsgType, WorkloadClass,
    select_path_with_reason, EffectivePaths, DEFAULT_MAX_TOTAL_FRAME,
};

// After reading bytes from your transport:
let (header, payload) = decode_frame(&buffer, DEFAULT_MAX_TOTAL_FRAME)?;
if let Err(e) = header.validate_v1() {
    // send NACK with e.error_code(), then continue with the next frame
}
// ... dispatch on header.msg_type, update metrics, etc.
```

---

## integration guide

concrete wiring for exo and knut, including the separate adapter binary, lives in `docs/04_ADAPTERS_EXO_KNUT.md`. the runnable template is `examples/loopback.rs`.

1. establish transport  
   implement `FabricTransport` for tb and for remote tcp+tls (your os apis, `tokio`, etc.). push every `recv` chunk into one `FrameReader` per path; close the connection when it returns an error.

2. tls / identity  
   terminate mtls (or equivalent) before or alongside frame decoding. map the authenticated peer to your internal peer id used in `HELLO`.

3. handshake  
   drive `SessionPhase` (or your own state machine): `HELLO` → `NEGOTIATE` → optional `LINK_PROBE` → data plane.

4. per-path flow control  
   maintain separate credit windows for tb vs. remote so a slow remote link does not throttle the tb queue (see plan and `flow_control`).

5. routing  
   feed measured metrics into `HysteresisState::tick`, build `EffectivePaths`, then call `select_path` or `select_path_with_reason` and set `header.selected_path` + emit `PATH_SWITCH_NOTICE` when the path changes.

6. retries  
   use `PathAwareRetry` + `path_for_retry` to match the intended same-path then alternate-path retry policy.

---

## foundation models

apple’s foundation models framework is the swift api an app calls. the app talks to a `LanguageModelSession`. behind that session sits the on-device system model, private cloud compute, a local mlx model, or a custom provider. this crate is the rust library for the frames between macs. the german note with the same boundary lives in `docs/07_FOUNDATION_MODELS.md`.

guided generation, tool calling, and token streaming stay in foundation models. a type conforms to `LanguageModel` (capabilities and configuration). a `LanguageModelExecutor` implements `prewarm` and `respond`. `MLXLanguageModel` from `MLXFoundationModels` already does this for one mlx model on the local machine. the same executor is where a cluster joins: it calls the rust adapter from `docs/04_ADAPTERS_EXO_KNUT.md`.

`SystemLanguageModel.default` runs on one apple-intelligence device. private cloud compute is apple’s own remote path and stays independent of `SelectedPath::RemoteTcp`.

the executor uses this crate like this:

1. `prewarm`  
   mtls is already done. then `HELLO` → `NEGOTIATE` → optional `LINK_PROBE` (`SessionPhase`, see `docs/02_PROTOCOL_SEMANTICS.md`).

2. `respond`  
   translate the session transcript into payloads, `encode_frame`, send through `DualPathTransport`. tokens return as `SEND` / `SEND_PART` and stream back into the session.

3. path choice  
   short answers and token streams use `WorkloadClass::Interactive` and `WorkloadClass::Streaming` (default `TbLocal`). weights and large transfers use `WorkloadClass::Batch` and `WorkloadClass::Replication` (default `RemoteTcp`). keep credit windows separate per path.

mlx keeps computing on each mac. the protocol moves the request and the tokens between nodes. exo or knut still implement `FabricTransport` on the link. the provider is a swift package next to that adapter. this repository does not contain it. `RuntimeId` stays a log marker. the thunderbolt driver stays in the integration layer (`docs/01_SLO_AND_SCOPE.md`).

---

## mcp server

an mcp server speaks json-rpc (tools, resources, prompts) on its own channel, usually stdio or http on the local machine. it sits beside the fabric. it does not replace `FabricTransport`. this crate stays on headers, path selection, and frames. a json-rpc message is payload inside `SEND` / `SEND_PART` when it has to reach another node. the german note with the same boundary lives in `docs/08_MCP_SERVER.md`.

two places share one translation:

1. server in front of the cluster  
   a host such as cursor calls tools (inference, path status) without a `LanguageModelSession`. this process is the client of the rust adapter in `docs/04_ADAPTERS_EXO_KNUT.md`. it runs `HELLO` / `NEGOTIATE`, encodes with `encode_frame`, and streams tokens from `SEND` back into the mcp tool result. foundation models stays the api for the swift app (`docs/07_FOUNDATION_MODELS.md`).

2. server as a model tool  
   while `respond` asks for a tool, the executor calls an mcp server. on the same mac the call stays local. on another node the executor packs the json-rpc message into a frame. `WorkloadClass::Interactive` defaults to `TbLocal`. the reply returns as `SEND` and becomes the tool result of the session. the peer process speaks mcp only locally. the thunderbolt link sees fabric frames only.

nothing in the crate changes. there is no mcp message type next to `MsgType`. tool calls are payload bytes. `IdempotencyCache` keeps a repeated `SEND` from running the same tool twice. large resource bodies use `WorkloadClass::Batch` and therefore `RemoteTcp`. credit windows stay separate per path.

mtls and the peer id stay in place before the first frame. an mcp server on a peer starts after that link exists. it does not open thunderbolt itself. the process lives next to the adapter, the same way the swift provider does. this repository does not contain it. `RuntimeId` stays a log marker.

---

## security

the protocol bytes alone do not authenticate peers. production deployments should enforce:

- mtls (or strong token-based mutual auth on every connection).
- peer identity binding (certificate / device identity), especially on direct-cable topologies.
- replay protection using `seq` / nonces as described in your deployment spec.
- rate limits and authorization per model / tenant.

use `SecurityChecklist::production_ready()` as a reminder gate in your startup or config validation.

---

## observability (grafana / prometheus)

expose prometheus metrics from your binary (counters by `msg_type`, `path`, `error_code`; histograms for latency; gauges for credits). grafana then uses prometheus as a datasource.

a concrete metric catalog and example promql live in `docs/06_GRAFANA_PROMETHEUS.md`.

a ready-made dashboard ships in `deploy/monitoring/grafana/`: traffic, nacks, path switches, flow control and latency, with the same thresholds as `deploy/monitoring/alerts.yml`. grafana loads it together with the prometheus datasource at startup; the start command is in `deploy/monitoring/README.md`.

---

## documentation in `docs/`

| file | topic |
|------|--------|
| `01_SLO_AND_SCOPE.md` | slos, tb vs. remote, v1 non-goals |
| `02_PROTOCOL_SEMANTICS.md` | message classes, handshake, delivery model |
| `03_WIRE_FORMAT_AND_COMPAT.md` | framing, forward compatibility |
| `04_ADAPTERS_EXO_KNUT.md` | adapter responsibilities, einbindungsschritte, `FabricLinkManager` notes |
| `05_TEST_COMPLIANCE_AND_ROLLOUT.md` | tests, fuzzing notes, shadow / canary rollout |
| `06_GRAFANA_PROMETHEUS.md` | grafana + prometheus monitoring |
| `07_FOUNDATION_MODELS.md` | foundation models session, executor, path mapping |
| `08_MCP_SERVER.md` | mcp server beside the adapter, json-rpc as frame payload |

(some design docs may be written in german; the readme and api are english-oriented for wider reuse.)

---

## compatibility and versioning

- `FrameHeaderV1.version`: must be `1` for this crate’s encoder/decoder.
- unknown `msgType`: receivers should `NACK` with `ERR_UNSUPPORTED_FEATURE` or drop per policy.
- field growth: prefer new message types or tlv-style payload extensions; keep the 32-byte header stable for v1 parsers.

---

## ci

github actions runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, and `cargo run --example loopback` on push and pull requests to `main` and `master`: [`.github/workflows/ci.yml`](.github/workflows/ci.yml). `tests/robustness.rs` feeds random and mutated bytes into every decoder and `FrameReader` and fails on any panic.

---

## license

dual-licensed under mit or apache-2.0, at your option, as stated in `Cargo.toml` (`SPDX-License-Identifier: MIT OR Apache-2.0`). full license texts: [mit](https://opensource.org/licenses/mit) · [apache-2.0](https://www.apache.org/licenses/license-2.0).

---

## contributing

issues and pull requests are welcome against [volkere/ai_fabric_protocol](https://github.com/volkere/ai_fabric_protocol). please run `cargo test` before submitting changes.
