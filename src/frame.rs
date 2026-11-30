//! 32-Byte-Frame-Header v1 (Little Endian), inkl. CRC32 über die ersten 28 Bytes.

use crate::constants::{
    ErrorCode, MsgType, PeerClass, SelectedPath, WorkloadClass, HEADER_LEN_V1, PROTOCOL_VERSION_V1,
};

/// Größe des binären Headers in Bytes.
pub const FRAME_HEADER_SIZE: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameHeaderV1 {
    pub version: u8,
    pub msg_type: u8,
    pub flags: u8,
    pub header_len: u8,
    pub stream_id: u32,
    pub seq: u32,
    pub ack_seq: u32,
    pub workload_class: u16,
    pub selected_path: u16,
    pub error_code: u16,
    pub reserved: u16,
    pub payload_len: u32,
    pub header_crc32: u32,
}

impl Default for FrameHeaderV1 {
    fn default() -> Self {
        Self {
            version: PROTOCOL_VERSION_V1,
            msg_type: MsgType::Hello as u8,
            flags: 0,
            header_len: HEADER_LEN_V1,
            stream_id: 0,
            seq: 0,
            ack_seq: 0,
            workload_class: WorkloadClass::Interactive as u16,
            selected_path: SelectedPath::TbLocal as u16,
            error_code: ErrorCode::Ok as u16,
            reserved: 0,
            payload_len: 0,
            header_crc32: 0,
        }
    }
}

impl FrameHeaderV1 {
    /// Serialisiert den Header (28 Bytes Nutzdaten) und setzt `header_crc32` korrekt.
    pub fn encode(&self) -> [u8; FRAME_HEADER_SIZE] {
        let mut buf = [0u8; FRAME_HEADER_SIZE];
        self.write_without_crc(&mut buf);
        let crc = crc32_over_header_prefix(&buf);
        buf[28..32].copy_from_slice(&crc.to_le_bytes());
        buf
    }

    fn write_without_crc(&self, buf: &mut [u8; FRAME_HEADER_SIZE]) {
        buf[0] = self.version;
        buf[1] = self.msg_type;
        buf[2] = self.flags;
        buf[3] = self.header_len;
        buf[4..8].copy_from_slice(&self.stream_id.to_le_bytes());
        buf[8..12].copy_from_slice(&self.seq.to_le_bytes());
        buf[12..16].copy_from_slice(&self.ack_seq.to_le_bytes());
        buf[16..18].copy_from_slice(&self.workload_class.to_le_bytes());
        buf[18..20].copy_from_slice(&self.selected_path.to_le_bytes());
        buf[20..22].copy_from_slice(&self.error_code.to_le_bytes());
        buf[22..24].copy_from_slice(&self.reserved.to_le_bytes());
        buf[24..28].copy_from_slice(&self.payload_len.to_le_bytes());
        buf[28..32].copy_from_slice(&[0u8; 4]);
    }

    pub fn decode(buf: &[u8; FRAME_HEADER_SIZE]) -> Result<Self, FrameDecodeError> {
        let stored_crc = u32::from_le_bytes(buf[28..32].try_into().unwrap());
        let expected = crc32_over_header_prefix(buf);
        if stored_crc != expected {
            return Err(FrameDecodeError::HeaderCrcMismatch {
                expected,
                got: stored_crc,
            });
        }
        let version = buf[0];
        if version != PROTOCOL_VERSION_V1 {
            return Err(FrameDecodeError::UnsupportedVersion(version));
        }
        let header_len = buf[3];
        if header_len != HEADER_LEN_V1 {
            return Err(FrameDecodeError::InvalidHeaderLen(header_len));
        }
        Ok(Self {
            version,
            msg_type: buf[1],
            flags: buf[2],
            header_len,
            stream_id: u32::from_le_bytes(buf[4..8].try_into().unwrap()),
            seq: u32::from_le_bytes(buf[8..12].try_into().unwrap()),
            ack_seq: u32::from_le_bytes(buf[12..16].try_into().unwrap()),
            workload_class: u16::from_le_bytes(buf[16..18].try_into().unwrap()),
            selected_path: u16::from_le_bytes(buf[18..20].try_into().unwrap()),
            error_code: u16::from_le_bytes(buf[20..22].try_into().unwrap()),
            reserved: u16::from_le_bytes(buf[22..24].try_into().unwrap()),
            payload_len: u32::from_le_bytes(buf[24..28].try_into().unwrap()),
            header_crc32: stored_crc,
        })
    }

    pub fn with_crc_recomputed(mut self) -> Self {
        let mut buf = [0u8; FRAME_HEADER_SIZE];
        self.write_without_crc(&mut buf);
        self.header_crc32 = crc32_over_header_prefix(&buf);
        self
    }

    /// Strikte v1-Prüfung nach `decode`: bekannte Enum-Werte und `reserved == 0`.
    ///
    /// `decode` prüft nur Struktur (CRC, Version, Header-Länge), damit ein Empfänger einen Frame
    /// mit unbekannten Werten noch mit `NACK` beantworten kann (`docs/03_WIRE_FORMAT_AND_COMPAT.md`).
    pub fn validate_v1(&self) -> Result<(), HeaderValidationError> {
        if MsgType::from_u8(self.msg_type).is_none() {
            return Err(HeaderValidationError::UnknownMsgType(self.msg_type));
        }
        if WorkloadClass::from_u16(self.workload_class).is_none() {
            return Err(HeaderValidationError::UnknownWorkloadClass(
                self.workload_class,
            ));
        }
        if SelectedPath::from_u16(self.selected_path).is_none() {
            return Err(HeaderValidationError::UnknownSelectedPath(
                self.selected_path,
            ));
        }
        if ErrorCode::from_u16(self.error_code).is_none() {
            return Err(HeaderValidationError::UnknownErrorCode(self.error_code));
        }
        if self.reserved != 0 {
            return Err(HeaderValidationError::ReservedNonZero(self.reserved));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderValidationError {
    UnknownMsgType(u8),
    UnknownWorkloadClass(u16),
    UnknownSelectedPath(u16),
    UnknownErrorCode(u16),
    ReservedNonZero(u16),
}

impl HeaderValidationError {
    /// Fehlercode für den `NACK` an den Sender.
    pub fn error_code(self) -> ErrorCode {
        match self {
            Self::UnknownMsgType(_) | Self::ReservedNonZero(_) => ErrorCode::UnsupportedFeature,
            Self::UnknownWorkloadClass(_)
            | Self::UnknownSelectedPath(_)
            | Self::UnknownErrorCode(_) => ErrorCode::InvalidFrame,
        }
    }
}

fn crc32_over_header_prefix(buf: &[u8; FRAME_HEADER_SIZE]) -> u32 {
    let mut h = crc32fast::Hasher::new();
    h.update(&buf[..28]);
    h.finalize()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameDecodeError {
    HeaderCrcMismatch { expected: u32, got: u32 },
    UnsupportedVersion(u8),
    InvalidHeaderLen(u8),
}

/// Minimales HELLO-Payload (Peer-Id 16 Byte + Version u16 + Features u32).
pub const HELLO_PAYLOAD_SIZE: usize = 16 + 2 + 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelloPayload {
    pub peer_id: [u8; 16],
    pub protocol_version: u16,
    pub features: u32,
}

impl HelloPayload {
    pub fn encode(&self) -> [u8; HELLO_PAYLOAD_SIZE] {
        let mut b = [0u8; HELLO_PAYLOAD_SIZE];
        b[..16].copy_from_slice(&self.peer_id);
        b[16..18].copy_from_slice(&self.protocol_version.to_le_bytes());
        b[18..22].copy_from_slice(&self.features.to_le_bytes());
        b
    }

    pub fn decode(slice: &[u8]) -> Result<Self, PayloadError> {
        if slice.len() < HELLO_PAYLOAD_SIZE {
            return Err(PayloadError::TooShort);
        }
        let mut peer_id = [0u8; 16];
        peer_id.copy_from_slice(&slice[..16]);
        Ok(Self {
            peer_id,
            protocol_version: u16::from_le_bytes(slice[16..18].try_into().unwrap()),
            features: u32::from_le_bytes(slice[18..22].try_into().unwrap()),
        })
    }
}

/// NEGOTIATE: peer_class u8, compression u8, reserved u8, reserved u8, max_frame u32.
pub const NEGOTIATE_PAYLOAD_SIZE: usize = 4 + 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegotiatePayload {
    pub peer_class: PeerClass,
    pub compression: u8,
    pub max_frame: u32,
}

impl NegotiatePayload {
    pub fn encode(&self) -> [u8; NEGOTIATE_PAYLOAD_SIZE] {
        let mut b = [0u8; NEGOTIATE_PAYLOAD_SIZE];
        b[0] = self.peer_class as u8;
        b[1] = self.compression;
        b[2] = 0;
        b[3] = 0;
        b[4..8].copy_from_slice(&self.max_frame.to_le_bytes());
        b
    }

    pub fn decode(slice: &[u8]) -> Result<Self, PayloadError> {
        if slice.len() < NEGOTIATE_PAYLOAD_SIZE {
            return Err(PayloadError::TooShort);
        }
        let pc = PeerClass::from_u8(slice[0]).ok_or(PayloadError::InvalidPeerClass)?;
        Ok(Self {
            peer_class: pc,
            compression: slice[1],
            max_frame: u32::from_le_bytes(slice[4..8].try_into().unwrap()),
        })
    }
}

/// SEND: idempotency_key 16 Byte + body (variabel; hier nur Key).
pub const SEND_IDEMPOTENCY_KEY_LEN: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendIdempotencyPrefix {
    pub idempotency_key: [u8; SEND_IDEMPOTENCY_KEY_LEN],
}

impl SendIdempotencyPrefix {
    pub fn encode(&self) -> [u8; SEND_IDEMPOTENCY_KEY_LEN] {
        self.idempotency_key
    }

    pub fn decode_prefix(slice: &[u8]) -> Result<Self, PayloadError> {
        if slice.len() < SEND_IDEMPOTENCY_KEY_LEN {
            return Err(PayloadError::TooShort);
        }
        let mut idempotency_key = [0u8; SEND_IDEMPOTENCY_KEY_LEN];
        idempotency_key.copy_from_slice(&slice[..SEND_IDEMPOTENCY_KEY_LEN]);
        Ok(Self { idempotency_key })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PayloadError {
    TooShort,
    InvalidPeerClass,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{flags, ErrorCode, MsgType, PeerClass, SelectedPath, WorkloadClass};

    #[test]
    fn roundtrip_header() {
        let h = FrameHeaderV1 {
            version: PROTOCOL_VERSION_V1,
            msg_type: MsgType::Send as u8,
            flags: flags::ACK_REQUIRED,
            header_len: HEADER_LEN_V1,
            stream_id: 0x11223344,
            seq: 7,
            ack_seq: 6,
            workload_class: WorkloadClass::Batch as u16,
            selected_path: SelectedPath::RemoteTcp as u16,
            error_code: ErrorCode::Ok as u16,
            reserved: 0,
            payload_len: 4096,
            header_crc32: 0,
        };
        let enc = h.with_crc_recomputed().encode();
        let dec = FrameHeaderV1::decode(&enc).unwrap();
        assert_eq!(dec.stream_id, 0x11223344);
        assert_eq!(dec.seq, 7);
        assert_eq!(dec.payload_len, 4096);
        assert_eq!(dec.msg_type, MsgType::Send as u8);
    }

    #[test]
    fn reject_bad_version() {
        let mut h = FrameHeaderV1::default().with_crc_recomputed();
        h.version = 2;
        let enc = h.encode();
        assert!(matches!(
            FrameHeaderV1::decode(&enc),
            Err(FrameDecodeError::UnsupportedVersion(2))
        ));
    }

    #[test]
    fn reject_bad_crc() {
        let mut enc = FrameHeaderV1::default().with_crc_recomputed().encode();
        enc[28] ^= 0xFF;
        assert!(matches!(
            FrameHeaderV1::decode(&enc),
            Err(FrameDecodeError::HeaderCrcMismatch { .. })
        ));
    }

    #[test]
    fn validate_v1_accepts_default_and_rejects_unknown_values() {
        assert_eq!(FrameHeaderV1::default().validate_v1(), Ok(()));

        let unknown_msg = FrameHeaderV1 {
            msg_type: 0x7F,
            ..FrameHeaderV1::default()
        };
        let err = unknown_msg.validate_v1().unwrap_err();
        assert_eq!(err, HeaderValidationError::UnknownMsgType(0x7F));
        assert_eq!(err.error_code(), ErrorCode::UnsupportedFeature);

        let reserved = FrameHeaderV1 {
            reserved: 1,
            ..FrameHeaderV1::default()
        };
        assert_eq!(
            reserved.validate_v1(),
            Err(HeaderValidationError::ReservedNonZero(1))
        );

        let bad_path = FrameHeaderV1 {
            selected_path: 9,
            ..FrameHeaderV1::default()
        };
        let err = bad_path.validate_v1().unwrap_err();
        assert_eq!(err.error_code(), ErrorCode::InvalidFrame);
    }

    #[test]
    fn decode_keeps_unknown_msg_type_for_nack() {
        let h = FrameHeaderV1 {
            msg_type: 0x7F,
            ..FrameHeaderV1::default()
        };
        let dec = FrameHeaderV1::decode(&h.encode()).unwrap();
        assert_eq!(dec.msg_type, 0x7F);
    }

    #[test]
    fn peer_class_compat() {
        assert!(PeerClass::Hybrid.compatible_with(PeerClass::TbOnly));
        assert!(PeerClass::TbOnly.compatible_with(PeerClass::TbOnly));
        assert!(!PeerClass::TbOnly.compatible_with(PeerClass::RemoteOnly));
    }

    #[test]
    fn hello_negotiate_roundtrip() {
        let hello = HelloPayload {
            peer_id: *b"0123456789abcdef",
            protocol_version: 1,
            features: 0xdeadbeef,
        };
        let hbuf = hello.encode();
        let h2 = HelloPayload::decode(&hbuf).unwrap();
        assert_eq!(hello, h2);

        let neg = NegotiatePayload {
            peer_class: PeerClass::Hybrid,
            compression: 1,
            max_frame: 65536,
        };
        let nbuf = neg.encode();
        let n2 = NegotiatePayload::decode(&nbuf).unwrap();
        assert_eq!(neg.peer_class, n2.peer_class);
        assert_eq!(neg.max_frame, n2.max_frame);
    }
}
