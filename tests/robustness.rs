//! Decoder dürfen auf beliebigen Eingaben nicht paniken (stabiler Ersatz für ein Fuzz-Ziel).

use ki_fabric_protocol::{
    decode_frame, encode_frame, CreditWindow, FrameHeaderV1, FrameReader, HelloPayload, MsgType,
    NegotiatePayload, SendIdempotencyPrefix, FRAME_HEADER_SIZE,
};

const ITERATIONS: usize = 20_000;
const MAX_TOTAL: u32 = 4096;

/// Deterministischer xorshift64, damit Fehlschläge reproduzierbar sind.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }

    fn bytes(&mut self, len: usize) -> Vec<u8> {
        (0..len).map(|_| self.next_u64() as u8).collect()
    }
}

fn exercise(bytes: &[u8]) {
    let _ = decode_frame(bytes, MAX_TOTAL);
    if let Ok(header) =
        <&[u8; FRAME_HEADER_SIZE]>::try_from(bytes.get(..FRAME_HEADER_SIZE).unwrap_or(&[]))
    {
        if let Ok(h) = FrameHeaderV1::decode(header) {
            let _ = h.validate_v1();
        }
    }
    let _ = HelloPayload::decode(bytes);
    let _ = NegotiatePayload::decode(bytes);
    let _ = SendIdempotencyPrefix::decode_prefix(bytes);
    let _ = CreditWindow::decode(bytes);

    let mut reader = FrameReader::new(MAX_TOTAL);
    for chunk in bytes.chunks(7) {
        reader.push(chunk);
        while let Ok(Some(_)) = reader.next_frame() {}
    }
}

#[test]
fn random_bytes_never_panic() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for _ in 0..ITERATIONS {
        let len = rng.below(128);
        exercise(&rng.bytes(len));
    }
}

#[test]
fn mutated_valid_frames_never_panic() {
    let mut rng = Rng(0xD1B5_4A32_D192_ED03);
    let payload = b"payload";
    let header = FrameHeaderV1 {
        msg_type: MsgType::Send as u8,
        payload_len: payload.len() as u32,
        ..FrameHeaderV1::default()
    };
    let mut valid = Vec::new();
    encode_frame(&mut valid, &header, payload).unwrap();

    for _ in 0..ITERATIONS {
        let mut bytes = valid.clone();
        for _ in 0..=rng.below(4) {
            let i = rng.below(bytes.len());
            bytes[i] = rng.next_u64() as u8;
        }
        bytes.truncate(rng.below(bytes.len() + 1));
        exercise(&bytes);
    }
}
