//! Integration / Compliance-Szenarien (Plan §8 / §10.8).

use ki_fabric_protocol::{
    decode_frame, encode_frame, select_path, select_path_with_reason, CreditWindow, EffectivePaths,
    FrameHeaderV1, HelloPayload, NegotiatePayload, PeerClass, WireError, WorkloadClass,
    DEFAULT_MAX_TOTAL_FRAME, HEADER_LEN_V1, PROTOCOL_VERSION_V1,
};
use ki_fabric_protocol::{MsgType, SelectedPath};

fn send_header(stream: u32, seq: u32, payload_len: u32) -> FrameHeaderV1 {
    let mut h = FrameHeaderV1 {
        version: PROTOCOL_VERSION_V1,
        msg_type: MsgType::Send as u8,
        flags: 0,
        header_len: HEADER_LEN_V1,
        stream_id: stream,
        seq,
        ack_seq: 0,
        workload_class: WorkloadClass::Interactive as u16,
        selected_path: SelectedPath::TbLocal as u16,
        error_code: 0,
        reserved: 0,
        payload_len,
        header_crc32: 0,
    };
    h.with_crc_recomputed()
}

#[test]
fn wire_rejects_payload_len_mismatch_on_encode() {
    let h = send_header(1, 1, 5).with_crc_recomputed();
    let wrong_payload = [0u8; 3];
    let mut buf = Vec::new();
    assert!(matches!(
        encode_frame(&mut buf, &h, &wrong_payload),
        Err(WireError::PayloadLenMismatch { .. })
    ));
}

#[test]
fn negotiate_peer_class_matrix() {
    assert!(PeerClass::Hybrid.compatible_with(PeerClass::RemoteOnly));
    assert!(!PeerClass::TbOnly.compatible_with(PeerClass::RemoteOnly));
    let n = NegotiatePayload {
        peer_class: PeerClass::Hybrid,
        compression: 0,
        max_frame: 1_048_576,
    };
    let b = n.encode();
    let n2 = NegotiatePayload::decode(&b).unwrap();
    assert_eq!(n2.max_frame, 1_048_576);
}

#[test]
fn path_matrix_matches_reason() {
    let e = EffectivePaths {
        tb_available: true,
        tb_overloaded: false,
        tb_unstable: true,
        remote_available: true,
        remote_degraded: false,
        spare_capacity_tb: true,
    };
    let p = select_path(e, WorkloadClass::Interactive);
    let (p2, _) = select_path_with_reason(e, WorkloadClass::Interactive);
    assert_eq!(p, p2);
    assert_eq!(p, SelectedPath::RemoteTcp);
}

#[test]
fn hello_roundtrip() {
    let h = HelloPayload {
        peer_id: *b"abcdef0123456789",
        protocol_version: 1,
        features: 0,
    };
    let b = h.encode();
    assert_eq!(HelloPayload::decode(&b).unwrap(), h);
}

#[test]
fn credit_window_roundtrip() {
    let c = CreditWindow {
        stream_id: 42,
        credits_bytes: 100_000,
    };
    let b = c.encode();
    assert_eq!(CreditWindow::decode(&b).unwrap(), c);
}
