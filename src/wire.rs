//! Länge-präfixiertes Framing: `u32 total_len` + Header + Payload.

use crate::frame::{FrameDecodeError, FrameHeaderV1, FRAME_HEADER_SIZE};

/// Maximale sinnvolle Frame-Größe wenn kein NEGOTIATE (Default-Schutz).
pub const DEFAULT_MAX_TOTAL_FRAME: u32 = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WireError {
    BufferTooShort,
    LengthMismatch {
        total_len: u32,
        header_payload_len: u32,
    },
    TotalLenExceedsMax {
        total_len: u32,
        max: u32,
    },
    /// `total_len` kleiner als der 32-Byte-Header.
    TotalLenBelowHeader {
        total_len: u32,
    },
    PayloadLenMismatch {
        header_payload_len: u32,
        actual: usize,
    },
    FrameDecode(FrameDecodeError),
}

const LEN_PREFIX: usize = 4;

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
    let total = (FRAME_HEADER_SIZE as u32)
        .checked_add(header.payload_len)
        .ok_or(WireError::TotalLenExceedsMax {
            total_len: u32::MAX,
            max: u32::MAX,
        })?;
    out.clear();
    out.extend_from_slice(&total.to_le_bytes());
    out.extend_from_slice(&header.encode());
    out.extend_from_slice(payload);
    Ok(())
}

fn check_total_len(total_len: u32, max_total: u32) -> Result<(), WireError> {
    if total_len > max_total {
        return Err(WireError::TotalLenExceedsMax {
            total_len,
            max: max_total,
        });
    }
    if total_len < FRAME_HEADER_SIZE as u32 {
        return Err(WireError::TotalLenBelowHeader { total_len });
    }
    Ok(())
}

/// Dekodiert einen Wire-Frame aus `buf` (beginnend bei Offset 0).
pub fn decode_frame(buf: &[u8], max_total: u32) -> Result<(FrameHeaderV1, &[u8]), WireError> {
    if buf.len() < LEN_PREFIX {
        return Err(WireError::BufferTooShort);
    }
    let total_len = u32::from_le_bytes(buf[0..LEN_PREFIX].try_into().unwrap());
    check_total_len(total_len, max_total)?;
    let need = LEN_PREFIX + total_len as usize;
    if buf.len() < need {
        return Err(WireError::BufferTooShort);
    }
    let hdr_end = LEN_PREFIX + FRAME_HEADER_SIZE;
    let header_bytes: &[u8; FRAME_HEADER_SIZE] = buf[LEN_PREFIX..hdr_end]
        .try_into()
        .map_err(|_| WireError::BufferTooShort)?;
    let header = FrameHeaderV1::decode(header_bytes).map_err(WireError::FrameDecode)?;
    let expected_total = (FRAME_HEADER_SIZE as u64) + u64::from(header.payload_len);
    if expected_total != u64::from(total_len) {
        return Err(WireError::LengthMismatch {
            total_len,
            header_payload_len: header.payload_len,
        });
    }
    let payload = &buf[hdr_end..need];
    Ok((header, payload))
}

/// Sammelt Bytes aus einem Strom (`FabricTransport::recv` liefert Teilstücke) und gibt
/// vollständige Frames zurück.
///
/// `total_len` wird schon vor dem Eintreffen der Payload gegen `max_total` geprüft, damit ein
/// Peer keine beliebig großen Puffer erzwingt. Nach einem `Err` ist die Rahmung des Stroms
/// verloren; die Verbindung muss geschlossen werden.
#[derive(Debug)]
pub struct FrameReader {
    buf: Vec<u8>,
    max_total: u32,
}

impl FrameReader {
    pub fn new(max_total: u32) -> Self {
        Self {
            buf: Vec::new(),
            max_total,
        }
    }

    /// Obergrenze nach `NEGOTIATE.max_frame` anpassen.
    pub fn set_max_total(&mut self, max_total: u32) {
        self.max_total = max_total;
    }

    pub fn max_total(&self) -> u32 {
        self.max_total
    }

    pub fn push(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    /// Noch nicht zu einem Frame verarbeitete Bytes.
    pub fn buffered_len(&self) -> usize {
        self.buf.len()
    }

    /// Nächster vollständiger Frame; `Ok(None)`, solange Bytes fehlen.
    pub fn next_frame(&mut self) -> Result<Option<(FrameHeaderV1, Vec<u8>)>, WireError> {
        if self.buf.len() < LEN_PREFIX {
            return Ok(None);
        }
        let total_len = u32::from_le_bytes(self.buf[0..LEN_PREFIX].try_into().unwrap());
        check_total_len(total_len, self.max_total)?;
        let need = LEN_PREFIX + total_len as usize;
        if self.buf.len() < need {
            return Ok(None);
        }
        let (header, payload) = decode_frame(&self.buf[..need], self.max_total)?;
        let payload = payload.to_vec();
        self.buf.drain(..need);
        Ok(Some((header, payload)))
    }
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

    fn wire_bytes(seq: u32, payload: &[u8]) -> Vec<u8> {
        let h = FrameHeaderV1 {
            msg_type: MsgType::Send as u8,
            seq,
            payload_len: payload.len() as u32,
            ..FrameHeaderV1::default()
        };
        let mut v = Vec::new();
        encode_frame(&mut v, &h, payload).unwrap();
        v
    }

    #[test]
    fn decode_rejects_total_len_below_header_without_panic() {
        let buf = [0u8, 0, 0, 0];
        assert_eq!(
            decode_frame(&buf, DEFAULT_MAX_TOTAL_FRAME),
            Err(WireError::TotalLenBelowHeader { total_len: 0 })
        );
    }

    #[test]
    fn decode_rejects_payload_len_overflow_without_panic() {
        let h = FrameHeaderV1 {
            payload_len: u32::MAX,
            ..FrameHeaderV1::default()
        };
        let mut buf = (FRAME_HEADER_SIZE as u32).to_le_bytes().to_vec();
        buf.extend_from_slice(&h.encode());
        assert!(matches!(
            decode_frame(&buf, DEFAULT_MAX_TOTAL_FRAME),
            Err(WireError::LengthMismatch { .. })
        ));
    }

    #[test]
    fn reader_yields_frame_only_when_complete() {
        let bytes = wire_bytes(1, b"hello");
        let mut r = FrameReader::new(DEFAULT_MAX_TOTAL_FRAME);
        for b in &bytes[..bytes.len() - 1] {
            r.push(std::slice::from_ref(b));
            assert_eq!(r.next_frame().unwrap(), None);
        }
        r.push(&bytes[bytes.len() - 1..]);
        let (h, p) = r.next_frame().unwrap().unwrap();
        assert_eq!(h.seq, 1);
        assert_eq!(p, b"hello");
        assert_eq!(r.buffered_len(), 0);
    }

    #[test]
    fn reader_splits_multiple_frames_from_one_push() {
        let mut bytes = wire_bytes(1, b"a");
        bytes.extend(wire_bytes(2, b""));
        bytes.extend(&wire_bytes(3, b"ccc")[..10]);
        let mut r = FrameReader::new(DEFAULT_MAX_TOTAL_FRAME);
        r.push(&bytes);
        assert_eq!(r.next_frame().unwrap().unwrap().0.seq, 1);
        assert_eq!(r.next_frame().unwrap().unwrap().0.seq, 2);
        assert_eq!(r.next_frame().unwrap(), None);
        assert_eq!(r.buffered_len(), 10);
    }

    #[test]
    fn reader_rejects_oversized_frame_before_payload_arrives() {
        let bytes = wire_bytes(1, &[0u8; 64]);
        let mut r = FrameReader::new(DEFAULT_MAX_TOTAL_FRAME);
        r.set_max_total(FRAME_HEADER_SIZE as u32 + 16);
        r.push(&bytes[..LEN_PREFIX]);
        assert!(matches!(
            r.next_frame(),
            Err(WireError::TotalLenExceedsMax { .. })
        ));
    }
}
