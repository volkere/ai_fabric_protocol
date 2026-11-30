//! KI-Fabric Übertragungsprotokoll **v1** — Referenzimplementierung gemäß Plan
//! `ki-fabric-protokollvorgehen_510ae629.plan.md` (Datei wird nicht von diesem Crate geändert).
//!
//! Module: Header/Payload, Wire-Framing, Semantik, PathSelector/Policy, Flow-Control, Retry,
//! Session/Idempotenz, Adapter-Traits, Sicherheits-Checkliste. Spezifikation ergänzend in `docs/`.

pub mod adapter;
pub mod constants;
pub mod flow_control;
pub mod frame;
pub mod metrics;
pub mod path_policy;
pub mod path_selector;
pub mod retry;
pub mod security;
pub mod semantic;
pub mod session;
pub mod wire;

pub use adapter::{DualPathTransport, FabricTransport, RuntimeId, TransportError, TransportKind};
pub use constants::{
    ErrorCode, MsgType, PeerClass, SelectedPath, WorkloadClass, HEADER_LEN_V1, PROTOCOL_VERSION_V1,
};
pub use flow_control::{AdaptiveBatchConfig, AdaptiveBatchState, CreditWindow};
pub use frame::{
    FrameDecodeError, FrameHeaderV1, HeaderValidationError, HelloPayload, NegotiatePayload,
    PayloadError, SendIdempotencyPrefix, FRAME_HEADER_SIZE, HELLO_PAYLOAD_SIZE,
    NEGOTIATE_PAYLOAD_SIZE, SEND_IDEMPOTENCY_KEY_LEN,
};
pub use path_policy::{select_path_with_reason, SelectionReason};
pub use path_selector::{
    default_path, select_path, EffectivePaths, HysteresisConfig, HysteresisState, PathInputs,
    RemoteWindowMetrics, StreamPathSwitchLimiter, TbWindowMetrics,
};
pub use retry::{path_for_retry, PathAwareRetry, RetryAttempt};
pub use security::SecurityChecklist;
pub use semantic::{feature_bits, SessionPhase};
pub use session::{IdempotencyCache, InboundStreamState};
pub use wire::{decode_frame, encode_frame, FrameReader, WireError, DEFAULT_MAX_TOTAL_FRAME};
