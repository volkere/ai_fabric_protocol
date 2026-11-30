//! Einheitliche Prometheus-Namen und Label-Werte für Adapter.
//!
//! Die Namen entsprechen `deploy/monitoring/prometheus.yml`, `deploy/monitoring/alerts.yml` und
//! `docs/06_GRAFANA_PROMETHEUS.md`. Das Crate exportiert selbst keine Metriken; der Adapter
//! registriert sie in seinem `/metrics`-Handler.

use crate::constants::{ErrorCode, MsgType, SelectedPath, WorkloadClass};
use crate::path_policy::SelectionReason;

/// Counter, Labels `msg_type`, `path`.
pub const FRAMES_TOTAL: &str = "ai_fabric_frames_total";
/// Counter (Payload-Bytes), Labels `direction` (`rx` | `tx`), `path`.
pub const BYTES_TOTAL: &str = "ai_fabric_bytes_total";
/// Counter, Labels `error_code`, `path`.
pub const NACK_TOTAL: &str = "ai_fabric_nack_total";
/// Counter, Label `reason`.
pub const PATH_SWITCH_TOTAL: &str = "ai_fabric_path_switch_total";
/// Counter, Labels `attempt`, `path`.
pub const RETRY_TOTAL: &str = "ai_fabric_retry_total";
/// Counter, Label `path`: SEND mit bereits gesehenem Idempotency-Key.
pub const DUPLICATE_SEND_TOTAL: &str = "ai_fabric_duplicate_send_total";
/// Gauge, Label `peer`.
pub const CREDITS_REMAINING: &str = "ai_fabric_credits_remaining";
/// Gauge, Label `peer`.
pub const INFLIGHT_STREAMS: &str = "ai_fabric_inflight_streams";
/// Gauge, Label `peer`.
pub const TB_P95_QUEUE_DELAY_MS: &str = "ai_fabric_tb_p95_queue_delay_ms";
/// Histogramm, Label `peer`.
pub const REMOTE_RTT_MS: &str = "ai_fabric_remote_rtt_ms";
/// Histogramm, Label `workload_class`.
pub const STREAM_LATENCY_MS: &str = "ai_fabric_stream_latency_ms";

pub fn msg_type_label(m: MsgType) -> &'static str {
    match m {
        MsgType::Hello => "hello",
        MsgType::Negotiate => "negotiate",
        MsgType::LinkProbe => "link_probe",
        MsgType::Send => "send",
        MsgType::SendPart => "send_part",
        MsgType::Ack => "ack",
        MsgType::Nack => "nack",
        MsgType::CreditUpdate => "credit_update",
        MsgType::Heartbeat => "heartbeat",
        MsgType::Cancel => "cancel",
        MsgType::PathHint => "path_hint",
        MsgType::PathSwitchNotice => "path_switch_notice",
    }
}

pub fn path_label(p: SelectedPath) -> &'static str {
    match p {
        SelectedPath::TbLocal => "tb_local",
        SelectedPath::RemoteTcp => "remote_tcp",
    }
}

pub fn workload_class_label(w: WorkloadClass) -> &'static str {
    match w {
        WorkloadClass::Interactive => "interactive",
        WorkloadClass::Streaming => "streaming",
        WorkloadClass::Batch => "batch",
        WorkloadClass::Replication => "replication",
    }
}

pub fn error_code_label(e: ErrorCode) -> &'static str {
    match e {
        ErrorCode::Ok => "OK",
        ErrorCode::UnsupportedVersion => "ERR_UNSUPPORTED_VERSION",
        ErrorCode::UnsupportedFeature => "ERR_UNSUPPORTED_FEATURE",
        ErrorCode::AuthFailed => "ERR_AUTH_FAILED",
        ErrorCode::ReplayDetected => "ERR_REPLAY_DETECTED",
        ErrorCode::InvalidFrame => "ERR_INVALID_FRAME",
        ErrorCode::FlowControl => "ERR_FLOW_CONTROL",
        ErrorCode::StreamNotFound => "ERR_STREAM_NOT_FOUND",
        ErrorCode::PathUnavailable => "ERR_PATH_UNAVAILABLE",
        ErrorCode::Timeout => "ERR_TIMEOUT",
        ErrorCode::Overloaded => "ERR_OVERLOADED",
    }
}

pub fn selection_reason_label(r: SelectionReason) -> &'static str {
    match r {
        SelectionReason::DefaultWorkloadHealthy => "default_workload_healthy",
        SelectionReason::TbPreferredHealthy => "tb_preferred_healthy",
        SelectionReason::TbOverloadedFallbackRemote => "tb_overloaded_fallback_remote",
        SelectionReason::TbUnstableFallbackRemote => "tb_unstable_fallback_remote",
        SelectionReason::TbBlockedRemoteFallback => "tb_blocked_remote_fallback",
        SelectionReason::TbBlockedNoRemoteFail => "tb_blocked_no_remote_fail",
        SelectionReason::RemotePreferredHealthy => "remote_preferred_healthy",
        SelectionReason::RemoteDegradedTbSpareCapacity => "remote_degraded_tb_spare_capacity",
        SelectionReason::RemoteBlockedTbFallback => "remote_blocked_tb_fallback",
        SelectionReason::RemoteBlockedNoTbFail => "remote_blocked_no_tb_fail",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_match_monitoring_config() {
        assert_eq!(error_code_label(ErrorCode::AuthFailed), "ERR_AUTH_FAILED");
        assert_eq!(path_label(SelectedPath::TbLocal), "tb_local");
        assert_eq!(path_label(SelectedPath::RemoteTcp), "remote_tcp");
        assert!(FRAMES_TOTAL.starts_with("ai_fabric_"));
    }
}
