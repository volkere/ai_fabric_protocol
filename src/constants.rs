//! v1-Konstanten gemäß Plan-Spezifikation.

/// Protokollversion im Frame-Header.
pub const PROTOCOL_VERSION_V1: u8 = 1;

/// Feste Header-Länge in Bytes.
pub const HEADER_LEN_V1: u8 = 32;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MsgType {
    Hello = 0x01,
    Negotiate = 0x02,
    LinkProbe = 0x03,
    Send = 0x10,
    SendPart = 0x11,
    Ack = 0x20,
    Nack = 0x21,
    CreditUpdate = 0x30,
    Heartbeat = 0x31,
    Cancel = 0x32,
    PathHint = 0x40,
    PathSwitchNotice = 0x41,
}

impl MsgType {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x01 => Some(Self::Hello),
            0x02 => Some(Self::Negotiate),
            0x03 => Some(Self::LinkProbe),
            0x10 => Some(Self::Send),
            0x11 => Some(Self::SendPart),
            0x20 => Some(Self::Ack),
            0x21 => Some(Self::Nack),
            0x30 => Some(Self::CreditUpdate),
            0x31 => Some(Self::Heartbeat),
            0x32 => Some(Self::Cancel),
            0x40 => Some(Self::PathHint),
            0x41 => Some(Self::PathSwitchNotice),
            _ => None,
        }
    }
}

#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkloadClass {
    Interactive = 1,
    Streaming = 2,
    Batch = 3,
    Replication = 4,
}

impl WorkloadClass {
    pub fn from_u16(v: u16) -> Option<Self> {
        match v {
            1 => Some(Self::Interactive),
            2 => Some(Self::Streaming),
            3 => Some(Self::Batch),
            4 => Some(Self::Replication),
            _ => None,
        }
    }
}

#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelectedPath {
    TbLocal = 1,
    RemoteTcp = 2,
}

impl SelectedPath {
    pub fn from_u16(v: u16) -> Option<Self> {
        match v {
            1 => Some(Self::TbLocal),
            2 => Some(Self::RemoteTcp),
            _ => None,
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PeerClass {
    TbOnly = 1,
    RemoteOnly = 2,
    Hybrid = 3,
}

impl PeerClass {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::TbOnly),
            2 => Some(Self::RemoteOnly),
            3 => Some(Self::Hybrid),
            _ => None,
        }
    }

    /// Zwei Peers können gemeinsam verhandeln, wenn mindestens einer hybrid ist oder beide dieselbe Klasse haben.
    pub fn compatible_with(self, other: Self) -> bool {
        matches!(
            (self, other),
            (Self::Hybrid, _)
                | (_, Self::Hybrid)
                | (Self::TbOnly, Self::TbOnly)
                | (Self::RemoteOnly, Self::RemoteOnly)
        )
    }
}

#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorCode {
    Ok = 0x0000,
    UnsupportedVersion = 0x0001,
    UnsupportedFeature = 0x0002,
    AuthFailed = 0x0003,
    ReplayDetected = 0x0004,
    InvalidFrame = 0x0005,
    FlowControl = 0x0006,
    StreamNotFound = 0x0007,
    PathUnavailable = 0x0008,
    Timeout = 0x0009,
    Overloaded = 0x000A,
}

impl ErrorCode {
    pub fn from_u16(v: u16) -> Option<Self> {
        match v {
            0x0000 => Some(Self::Ok),
            0x0001 => Some(Self::UnsupportedVersion),
            0x0002 => Some(Self::UnsupportedFeature),
            0x0003 => Some(Self::AuthFailed),
            0x0004 => Some(Self::ReplayDetected),
            0x0005 => Some(Self::InvalidFrame),
            0x0006 => Some(Self::FlowControl),
            0x0007 => Some(Self::StreamNotFound),
            0x0008 => Some(Self::PathUnavailable),
            0x0009 => Some(Self::Timeout),
            0x000A => Some(Self::Overloaded),
            _ => None,
        }
    }

    pub fn as_u16(self) -> u16 {
        self as u16
    }
}

pub mod flags {
    pub const ACK_REQUIRED: u8 = 1 << 0;
    pub const COMPRESSED: u8 = 1 << 1;
    pub const ENCRYPTED: u8 = 1 << 2;
    pub const HAS_TRACE: u8 = 1 << 3;
}
