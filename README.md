# AI fabric protocol

**Rust crate:** `ki-fabric-protocol` (package/import name; GitHub repo: [`ai_fabric_protocol`](https://github.com/volkere/ai_fabric_protocol)).

**Reference implementation (Rust)** of a **version 1 wire protocol** for a small **AI fabric** cluster: a **Thunderbolt 4/5 mesh** as the primary low-latency path, with **optional remote peers** over **TCP/TLS**. The design targets **exo** and **knut** runtimes sharing the same semantics while using **pluggable transports**.

> **Repository:** [github.com/volkere/ai_fabric_protocol](https://github.com/volkere/ai_fabric_protocol)  
> This crate is published from that repo; the human-readable design notes that inspired it may live alongside your internal planning docs.

---

## Table of contents

1. [Goals and non-goals](#goals-and-non-goals)  
2. [What this crate provides](#what-this-crate-provides)  
3. [Architecture](#architecture)  
4. [Wire format (summary)](#wire-format-summary)  
5. [Crate layout](#crate-layout)  
6. [Quick start](#quick-start)  
7. [Integration guide](#integration-guide)  
8. [Security](#security)  
9. [Observability (Grafana / Prometheus)](#observability-grafana--prometheus)  
10. [Documentation in `docs/`](#documentation-in-docs)  
11. [Compatibility and versioning](#compatibility-and-versioning)  
12. [CI](#ci)  
13. [License](#license)

---

## Goals and non-goals

### Goals (v1)

- **Shared semantics** for exo and knut: same header, message types, and path-selection rules.
- **Low latency / high throughput** on the TB path; **robustness** on the remote path.
- **Hybrid routing**: `workloadClass` drives defaults; health + **hysteresis** drive failovers.
- **At-least-once** delivery with **idempotency keys** and **per-stream sequence** windows.
- **Credit-based** flow-control primitives and **path-aware retry** helpers.
- **Operational clarity**: explicit path decisions (`SelectionReason`) for telemetry and audits.

### Non-goals (v1)

- No global **exactly-once** guarantee across the whole fabric.
- No automatic dynamic **re-sharding** policy.
- No built-in **TLS stack** or **Thunderbolt driver** — those belong in your integration layer.
- No full **LINK_PROBE** payload or **compression/crypto** implementations — only hooks and docs.

---

## What this crate provides

| Layer | Responsibility |
|--------|----------------|
| **Constants** | `MsgType`, `WorkloadClass`, `SelectedPath`, `PeerClass`, `ErrorCode`, header flags |
| **Frame** | Fixed **32-byte LE header** with **CRC32** over the first 28 bytes; minimal **HELLO**, **NEGOTIATE**, **SEND** idempotency prefix |
| **Wire** | **Length-prefixed** frames: `u32 total_len` + header + payload, with consistency checks |
| **Path selection** | `select_path` + hysteresis from window metrics; `select_path_with_reason` for observability |
| **Flow control** | `CreditWindow` encoding; adaptive batching heuristic |
| **Reliability** | `InboundStreamState` (`seq > last_acked`); `IdempotencyCache`; `PathAwareRetry` |
| **Adapters** | `FabricTransport` trait + `DualPathTransport` multiplexer |
| **Security** | `SecurityChecklist` for production gates (mTLS, binding, replay window, etc.) |
| **Semantics** | `SessionPhase` handshake sketch; `feature_bits` for capability flags |

---

## Architecture

```text
                    ┌─────────────────────────────────────┐
                    │           Application               │
                    │  (exo / knut — your integration)   │
                    └──────────────┬────────────────────┘
                                   │
                    ┌──────────────▼────────────────────┐
                    │   AI fabric protocol (core)     │
                    │  decode_frame → handler           │
                    │  path_policy / flow_control       │
                    └──────────────┬────────────────────┘
              ┌────────────────────┼────────────────────┐
              ▼                    ▼                    ▼
      Thunderbolt path      UDS (same host)     Remote TCP+TLS
      (FabricTransport)     (optional)          (FabricTransport)
```

**Path selection** chooses between `tbLocal` and `remoteTcp` based on `WorkloadClass`, link availability, overload/unstable signals, and hysteresis (see `path_selector` and `path_policy`).

---

## Wire format (summary)

1. **Prefix:** `total_len: u32` (little-endian) = `32 + payload_len`.
2. **Header:** 32 bytes — see `FrameHeaderV1` in `src/frame.rs` (fields: `version`, `msgType`, `flags`, `streamId`, `seq`, `ackSeq`, `workloadClass`, `selectedPath`, `errorCode`, `payloadLen`, `headerCrc32`, …).
3. **Payload:** `payload_len` bytes; interpretation depends on `msgType`.

`encode_frame` / `decode_frame` enforce agreement between `total_len` and `header.payload_len`. See **`docs/03_WIRE_FORMAT_AND_COMPAT.md`** for compatibility rules.

---

## Crate layout

| Module | Description |
|--------|-------------|
| `constants` | Wire enums and flag bits |
| `frame` | Header and small structured payloads |
| `wire` | Framing envelope |
| `path_selector` | Core routing + hysteresis state machine |
| `path_policy` | `SelectionReason` and `select_path_with_reason` |
| `flow_control` | Credits + adaptive batch sizing helper |
| `retry` | Retry attempt ordering vs. path |
| `session` | Ack progression + idempotency cache |
| `adapter` | Transport abstraction |
| `security` | Production checklist struct |
| `semantic` | Handshake phase helper + feature bits |

Public re-exports are listed in **`src/lib.rs`**.

---

## Quick start

### Requirements

- [Rust](https://rustup.rs/) (stable), `cargo`.

### Clone and test

```bash
git clone https://github.com/volkere/ai_fabric_protocol.git
cd ai_fabric_protocol
cargo test
```

### Use as a dependency

In your `Cargo.toml` (path, git, or crates.io once published):

```toml
[dependencies]
ki-fabric-protocol = { git = "https://github.com/volkere/ai_fabric_protocol.git", branch = "main" }
```

Example (conceptual):

```rust
use ki_fabric_protocol::{
    decode_frame, encode_frame, FrameHeaderV1, MsgType, WorkloadClass,
    select_path_with_reason, EffectivePaths, DEFAULT_MAX_TOTAL_FRAME,
};

// After reading bytes from your transport:
let (header, payload) = decode_frame(&buffer, DEFAULT_MAX_TOTAL_FRAME)?;
// ... dispatch on header.msg_type, update metrics, etc.
```

---

## Integration guide

1. **Establish transport**  
   Implement `FabricTransport` for TB and for remote TCP+TLS (your OS APIs, `tokio`, etc.).

2. **TLS / identity**  
   Terminate **mTLS** (or equivalent) *before* or *alongside* frame decoding. Map the authenticated peer to your internal **peer id** used in `HELLO`.

3. **Handshake**  
   Drive `SessionPhase` (or your own state machine): `HELLO` → `NEGOTIATE` → optional `LINK_PROBE` → data plane.

4. **Per-path flow control**  
   Maintain separate **credit windows** for TB vs. remote so a slow remote link does not throttle the TB queue (see plan and `flow_control`).

5. **Routing**  
   Feed measured metrics into `HysteresisState::tick`, build `EffectivePaths`, then call `select_path` or `select_path_with_reason` and set `header.selected_path` + emit **`PATH_SWITCH_NOTICE`** when the path changes.

6. **Retries**  
   Use `PathAwareRetry` + `path_for_retry` to match the intended **same-path then alternate-path** retry policy.

---

## Security

The protocol bytes alone **do not authenticate** peers. Production deployments should enforce:

- **mTLS** (or strong token-based mutual auth on every connection).
- **Peer identity binding** (certificate / device identity), especially on direct-cable topologies.
- **Replay protection** using `seq` / nonces as described in your deployment spec.
- **Rate limits** and **authorization** per model / tenant.

Use `SecurityChecklist::production_ready()` as a **reminder gate** in your startup or config validation.

---

## Observability (Grafana / Prometheus)

Expose **Prometheus metrics** from your binary (counters by `msg_type`, `path`, `error_code`; histograms for latency; gauges for credits). Grafana then uses Prometheus as a datasource.

A concrete metric catalog and example PromQL live in **`docs/06_GRAFANA_PROMETHEUS.md`**.

---

## Documentation in `docs/`

| File | Topic |
|------|--------|
| `01_SLO_AND_SCOPE.md` | SLOs, TB vs. remote, v1 non-goals |
| `02_PROTOCOL_SEMANTICS.md` | Message classes, handshake, delivery model |
| `03_WIRE_FORMAT_AND_COMPAT.md` | Framing, forward compatibility |
| `04_ADAPTERS_EXO_KNUT.md` | Adapter responsibilities, `FabricLinkManager` notes |
| `05_TEST_COMPLIANCE_AND_ROLLOUT.md` | Tests, fuzzing notes, shadow / canary rollout |
| `06_GRAFANA_PROMETHEUS.md` | Grafana + Prometheus monitoring |

*(Some design docs may be written in German; the README and API are English-oriented for wider reuse.)*

---

## Compatibility and versioning

- **`FrameHeaderV1.version`**: must be `1` for this crate’s encoder/decoder.
- **Unknown `msgType`:** receivers should `NACK` with `ERR_UNSUPPORTED_FEATURE` or drop per policy.
- **Field growth:** prefer new message types or TLV-style payload extensions; keep the 32-byte header stable for v1 parsers.

---

## CI

GitHub Actions runs `cargo test --all-targets` on push and pull requests to **`main`** and **`master`**: [`.github/workflows/ci.yml`](.github/workflows/ci.yml).

---

## License

Dual-licensed under **MIT OR Apache-2.0**, at your option, as stated in `Cargo.toml` (`SPDX-License-Identifier: MIT OR Apache-2.0`). Full license texts: [MIT](https://opensource.org/licenses/MIT) · [Apache-2.0](https://www.apache.org/licenses/LICENSE-2.0).

---

## Contributing

Issues and pull requests are welcome against [volkere/ai_fabric_protocol](https://github.com/volkere/ai_fabric_protocol). Please run `cargo test` before submitting changes.
