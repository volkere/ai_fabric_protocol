//! Länge-präfixiertes Framing: `u32 total_len` + Header + Payload.

use crate::frame::{FrameDecodeError, FrameHeaderV1, FRAME_HEADER_SIZE};

/// Maximale sinnvolle Frame-Größe wenn kein NEGOTIATE (Default-Schutz).
pub const DEFAULT_MAX_TOTAL_FRAME: u32 = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WireError {
    BufferTooShort,
    LengthMismatch { total_len: u32, header_payload_len: u32 },
    TotalLenExceedsMax { total_len: u32, max: u32 },
    PayloadLenMismatch {
        header_payload_len: u32,
        actual: usize,
    },
    FrameDecode(FrameDecodeError),
}

/// Kodiert einen vollständigen Wire-Frame in `out` (präfixiert).
/// `out` wird geleert und neu befüllt.
pub fn encode_frame(
    out: &mut Vec<u8>,
    header: &FrameHeaderV1,
    payload: &[u8],
) -> Result<(), WireError> {
    if header.payload_len as usize != payload.len() {
        return Err(WireError::PayloadLenMismatch {
            header_payload_len: header.payload_len,
            actual: payload.len(),
        });
    }
    out.clear();
    let total = FRAME_HEADER_SIZE as u32 + header.payload_len;
    out.extend_from_slice(&total.to_le_bytes());
    out.extend_from_slice(&header.encode());
    out.extend_from_slice(payload);
    Ok(())
}

/// Dekodiert einen Wire-Frame aus `buf` (beginnend bei Offset 0).
pub fn decode_frame(buf: &[u8], max_total: u32) -> Result<(FrameHeaderV1, &[u8]), WireError> {
    if buf.len() < 4 {
        return Err(WireError::BufferTooShort);
    }
    let total_len = u32::from_le_bytes(buf[0..4].try_into().unwrap());
    if total_len > max_total {
        return Err(WireError::TotalLenExceedsMax {
            total_len,
            max: max_total,
        });
    }
    let need = 4 + total_len as usize;
    if buf.len() < need {
        return Err(WireError::BufferTooShort);
    }
    let hdr_start = 4;
    let hdr_end = hdr_start + FRAME_HEADER_SIZE;
    let header_bytes: &[u8; FRAME_HEADER_SIZE] = buf[hdr_start..hdr_end]
        .try_into()
        .map_err(|_| WireError::BufferTooShort)?;
    let header = FrameHeaderV1::decode(header_bytes).map_err(WireError::FrameDecode)?;
    let expected_total = FRAME_HEADER_SIZE as u32 + header.payload_len;
    if expected_total != total_len {
        return Err(WireError::LengthMismatch {
            total_len,
            header_payload_len: header.payload_len,
        });
    }
    let payload = &buf[hdr_end..need];
    Ok((header, payload))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{MsgType, WorkloadClass, HEADER_LEN_V1, PROTOCOL_VERSION_V1};
    use crate::frame::FrameHeaderV1;

    #[test]
    fn roundtrip_wire_frame() {
        let mut h = FrameHeaderV1 {
            version: PROTOCOL_VERSION_V1,
            msg_type: MsgType::Send as u8,
            flags: 0,
            header_len: HEADER_LEN_V1,
            stream_id: 1,
            seq: 10,
            ack_seq: 0,
            workload_class: WorkloadClass::Interactive as u16,
            selected_path: 1,
            error_code: 0,
            reserved: 0,
            payload_len: 3,
            header_crc32: 0,
        };
        h = h.with_crc_recomputed();
        let payload = [1u8, 2, 3];
        let mut v = Vec::new();
        encode_frame(&mut v, &h, &payload).unwrap();
        let (h2, p2) = decode_frame(&v, DEFAULT_MAX_TOTAL_FRAME).unwrap();
        assert_eq!(h2.seq, 10);
        assert_eq!(p2, payload.as_slice());
    }
}
