//! Referenz-Adapter: zwei Knoten im selben Prozess.
//!
//! Der Thunderbolt-Pfad ist ein Kanal im Speicher, der Remote-Pfad echtes TCP auf 127.0.0.1.
//! TLS fehlt bewusst: das Beispiel zeigt die Protokollschicht, nicht die Betriebssicherheit.
//!
//! ```text
//! cargo run --example loopback
//! cargo run --example loopback -- --serve-metrics   # danach /metrics auf 127.0.0.1:9100
//! ```

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use ki_fabric_protocol::metrics::{self, msg_type_label, path_label, selection_reason_label};
use ki_fabric_protocol::{
    encode_frame, path_for_retry, select_path_with_reason, DualPathTransport, EffectivePaths,
    ErrorCode, FabricTransport, FrameHeaderV1, FrameReader, HelloPayload, HysteresisConfig,
    HysteresisState, IdempotencyCache, InboundStreamState, MsgType, NegotiatePayload,
    PathAwareRetry, PathInputs, PeerClass, RemoteWindowMetrics, SelectedPath,
    SendIdempotencyPrefix, SessionPhase, StreamPathSwitchLimiter, TbWindowMetrics, TransportError,
    TransportKind, WorkloadClass, DEFAULT_MAX_TOTAL_FRAME, PROTOCOL_VERSION_V1,
    SEND_IDEMPOTENCY_KEY_LEN,
};

const METRICS_ADDR: &str = "127.0.0.1:9100";
const MAX_FRAME: u32 = 1024 * 1024;

// ---------------------------------------------------------------------------
// Transporte
// ---------------------------------------------------------------------------

/// Ersatz für den Thunderbolt-Link: ein Kanalpaar im Speicher.
struct MemoryTransport {
    tx: Sender<Vec<u8>>,
    rx: Receiver<Vec<u8>>,
    pending: Vec<u8>,
}

impl MemoryTransport {
    fn pair() -> (Self, Self) {
        let (tx_a, rx_b) = mpsc::channel();
        let (tx_b, rx_a) = mpsc::channel();
        (
            Self {
                tx: tx_a,
                rx: rx_a,
                pending: Vec::new(),
            },
            Self {
                tx: tx_b,
                rx: rx_b,
                pending: Vec::new(),
            },
        )
    }
}

impl FabricTransport for MemoryTransport {
    fn kind(&self) -> TransportKind {
        TransportKind::ThunderboltLocal
    }

    fn send(&mut self, bytes: &[u8]) -> Result<(), TransportError> {
        self.tx
            .send(bytes.to_vec())
            .map_err(|_| TransportError::Closed)
    }

    fn recv(&mut self, buf: &mut [u8]) -> Result<usize, TransportError> {
        if self.pending.is_empty() {
            self.pending = self.rx.recv().map_err(|_| TransportError::Closed)?;
        }
        let n = buf.len().min(self.pending.len());
        buf[..n].copy_from_slice(&self.pending[..n]);
        self.pending.drain(..n);
        Ok(n)
    }
}

struct TcpTransport {
    stream: TcpStream,
}

impl FabricTransport for TcpTransport {
    fn kind(&self) -> TransportKind {
        TransportKind::RemoteTcpTls
    }

    fn send(&mut self, bytes: &[u8]) -> Result<(), TransportError> {
        self.stream
            .write_all(bytes)
            .map_err(|_| TransportError::Io("tcp write"))
    }

    fn recv(&mut self, buf: &mut [u8]) -> Result<usize, TransportError> {
        match self.stream.read(buf) {
            Ok(0) => Err(TransportError::Closed),
            Ok(n) => Ok(n),
            Err(_) => Err(TransportError::Io("tcp read")),
        }
    }
}

// ---------------------------------------------------------------------------
// Metriken im Prometheus-Textformat
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Metrics {
    counters: Mutex<BTreeMap<String, u64>>,
}

impl Metrics {
    fn inc(&self, name: &str, labels: &[(&str, &str)], by: u64) {
        let labels = labels
            .iter()
            .map(|(k, v)| format!("{k}=\"{v}\""))
            .collect::<Vec<_>>()
            .join(",");
        let key = format!("{name}{{{labels}}}");
        *self.counters.lock().unwrap().entry(key).or_insert(0) += by;
    }

    fn render(&self) -> String {
        self.counters
            .lock()
            .unwrap()
            .iter()
            .map(|(k, v)| format!("{k} {v}\n"))
            .collect()
    }
}

// ---------------------------------------------------------------------------
// Frame-Hilfen
// ---------------------------------------------------------------------------

fn header(
    msg: MsgType,
    stream_id: u32,
    seq: u32,
    workload: WorkloadClass,
    path: SelectedPath,
    payload: &[u8],
) -> FrameHeaderV1 {
    FrameHeaderV1 {
        msg_type: msg as u8,
        stream_id,
        seq,
        workload_class: workload as u16,
        selected_path: path as u16,
        payload_len: payload.len() as u32,
        ..FrameHeaderV1::default()
    }
}

fn send_frame<T: FabricTransport>(
    t: &mut T,
    h: &FrameHeaderV1,
    payload: &[u8],
) -> Result<(), TransportError> {
    let mut out = Vec::new();
    encode_frame(&mut out, h, payload).map_err(|_| TransportError::Io("encode"))?;
    t.send(&out)
}

/// Liest vom Transport, bis der Reader einen vollständigen Frame liefert.
fn recv_frame<T: FabricTransport>(
    t: &mut T,
    reader: &mut FrameReader,
) -> Result<(FrameHeaderV1, Vec<u8>), TransportError> {
    let mut buf = [0u8; 4096];
    loop {
        match reader.next_frame() {
            Ok(Some(frame)) => return Ok(frame),
            Ok(None) => {}
            Err(_) => return Err(TransportError::Io("invalid frame")),
        }
        let n = t.recv(&mut buf)?;
        reader.push(&buf[..n]);
    }
}

fn path_of(h: &FrameHeaderV1) -> SelectedPath {
    SelectedPath::from_u16(h.selected_path).unwrap_or(SelectedPath::TbLocal)
}

// ---------------------------------------------------------------------------
// Knoten B: antwortet auf beiden Pfaden, teilt den Sitzungszustand
// ---------------------------------------------------------------------------

struct ServerState {
    phase: SessionPhase,
    inbound: InboundStreamState,
    idempotency: IdempotencyCache,
}

fn serve_path<T: FabricTransport>(
    mut transport: T,
    path: SelectedPath,
    state: Arc<Mutex<ServerState>>,
    metrics: Arc<Metrics>,
) {
    let mut reader = FrameReader::new(DEFAULT_MAX_TOTAL_FRAME);
    let peer = ("peer", "node-b");
    loop {
        let (h, payload) = match recv_frame(&mut transport, &mut reader) {
            Ok(frame) => frame,
            Err(TransportError::Closed) => return,
            Err(e) => {
                println!("  [b] {} geschlossen: {e:?}", path_label(path));
                return;
            }
        };
        if let Err(e) = h.validate_v1() {
            let nack = FrameHeaderV1 {
                error_code: e.error_code() as u16,
                ..header(
                    MsgType::Nack,
                    h.stream_id,
                    h.seq,
                    WorkloadClass::Interactive,
                    path,
                    &[],
                )
            };
            let _ = send_frame(&mut transport, &nack, &[]);
            continue;
        }
        let msg = MsgType::from_u8(h.msg_type).expect("validate_v1 prüft msg_type");
        metrics.inc(
            metrics::FRAMES_TOTAL,
            &[
                peer,
                ("msg_type", msg_type_label(msg)),
                ("path", path_label(path)),
            ],
            1,
        );
        metrics.inc(
            metrics::BYTES_TOTAL,
            &[peer, ("direction", "rx"), ("path", path_label(path))],
            payload.len() as u64,
        );

        let mut st = state.lock().unwrap();
        let Some(next) = st.phase.on_msg(msg) else {
            drop(st);
            let nack = FrameHeaderV1 {
                error_code: ErrorCode::InvalidFrame as u16,
                ..header(
                    MsgType::Nack,
                    h.stream_id,
                    h.seq,
                    WorkloadClass::Interactive,
                    path,
                    &[],
                )
            };
            let _ = send_frame(&mut transport, &nack, &[]);
            continue;
        };
        st.phase = next;

        match msg {
            MsgType::Hello => {
                drop(st);
                let hello = HelloPayload::decode(&payload).expect("hello payload");
                println!(
                    "  [b] HELLO von {} über {}",
                    String::from_utf8_lossy(&hello.peer_id),
                    path_label(path)
                );
                let reply = HelloPayload {
                    peer_id: *b"node-b..........",
                    protocol_version: u16::from(PROTOCOL_VERSION_V1),
                    features: 0,
                }
                .encode();
                let h = header(
                    MsgType::Hello,
                    0,
                    0,
                    WorkloadClass::Interactive,
                    path,
                    &reply,
                );
                let _ = send_frame(&mut transport, &h, &reply);
            }
            MsgType::Negotiate => {
                drop(st);
                let theirs = NegotiatePayload::decode(&payload).expect("negotiate payload");
                let ours = NegotiatePayload {
                    peer_class: PeerClass::Hybrid,
                    compression: 0,
                    max_frame: theirs.max_frame.min(MAX_FRAME),
                };
                assert!(ours.peer_class.compatible_with(theirs.peer_class));
                reader.set_max_total(ours.max_frame);
                println!("  [b] NEGOTIATE: max_frame = {} Bytes", ours.max_frame);
                let reply = ours.encode();
                let h = header(
                    MsgType::Negotiate,
                    0,
                    0,
                    WorkloadClass::Interactive,
                    path,
                    &reply,
                );
                let _ = send_frame(&mut transport, &h, &reply);
            }
            MsgType::Send => {
                let key = SendIdempotencyPrefix::decode_prefix(&payload).expect("idempotency key");
                let body = &payload[SEND_IDEMPOTENCY_KEY_LEN..];
                let fresh_seq = st.inbound.should_accept(h.stream_id, h.seq);
                let fresh_key = st.idempotency.check_or_insert(&key.idempotency_key);
                if fresh_seq && fresh_key {
                    st.inbound.record_ack(h.stream_id, h.seq);
                    println!(
                        "  [b] SEND stream {} seq {} über {}: \"{}\" -> ausgeführt",
                        h.stream_id,
                        h.seq,
                        path_label(path),
                        String::from_utf8_lossy(body)
                    );
                } else {
                    metrics.inc(
                        metrics::DUPLICATE_SEND_TOTAL,
                        &[peer, ("path", path_label(path))],
                        1,
                    );
                    println!(
                        "  [b] SEND stream {} seq {} über {}: Duplikat -> nur erneut bestätigt",
                        h.stream_id,
                        h.seq,
                        path_label(path)
                    );
                }
                drop(st);
                let workload = WorkloadClass::from_u16(h.workload_class)
                    .expect("validate_v1 prüft workload_class");
                let ack = FrameHeaderV1 {
                    ack_seq: h.seq,
                    ..header(MsgType::Ack, h.stream_id, h.seq, workload, path, &[])
                };
                let _ = send_frame(&mut transport, &ack, &[]);
            }
            MsgType::PathSwitchNotice => {
                drop(st);
                println!(
                    "  [b] PATH_SWITCH_NOTICE stream {}: weiter über {} ({})",
                    h.stream_id,
                    path_label(path_of(&h)),
                    String::from_utf8_lossy(&payload)
                );
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Knoten A: wählt den Pfad, sendet und wartet auf Antworten
// ---------------------------------------------------------------------------

struct Client {
    dual: DualPathTransport<MemoryTransport, TcpTransport>,
    tb_reader: FrameReader,
    remote_reader: FrameReader,
    metrics: Arc<Metrics>,
}

impl Client {
    fn request(
        &mut self,
        path: SelectedPath,
        h: &FrameHeaderV1,
        payload: &[u8],
    ) -> (FrameHeaderV1, Vec<u8>) {
        self.notify(path, h, payload);
        let reply = match path {
            SelectedPath::TbLocal => recv_frame(&mut self.dual.tb, &mut self.tb_reader),
            SelectedPath::RemoteTcp => recv_frame(&mut self.dual.remote, &mut self.remote_reader),
        }
        .expect("antwort");
        if let Some(msg) = MsgType::from_u8(reply.0.msg_type) {
            self.metrics.inc(
                metrics::FRAMES_TOTAL,
                &[
                    ("peer", "node-a"),
                    ("msg_type", msg_type_label(msg)),
                    ("path", path_label(path)),
                ],
                1,
            );
        }
        reply
    }

    /// Frame ohne erwartete Antwort.
    fn notify(&mut self, path: SelectedPath, h: &FrameHeaderV1, payload: &[u8]) {
        let mut out = Vec::new();
        encode_frame(&mut out, h, payload).expect("encode");
        self.dual.send_on(path, &out).expect("send");
        self.metrics.inc(
            metrics::BYTES_TOTAL,
            &[
                ("peer", "node-a"),
                ("direction", "tx"),
                ("path", path_label(path)),
            ],
            payload.len() as u64,
        );
    }

    fn set_max_frame(&mut self, max: u32) {
        self.tb_reader.set_max_total(max);
        self.remote_reader.set_max_total(max);
    }
}

fn send_payload(key: u8, body: &str) -> Vec<u8> {
    let mut p = SendIdempotencyPrefix {
        idempotency_key: [key; SEND_IDEMPOTENCY_KEY_LEN],
    }
    .encode()
    .to_vec();
    p.extend_from_slice(body.as_bytes());
    p
}

fn choose(
    state: &HysteresisState,
    cfg: &HysteresisConfig,
    workload: WorkloadClass,
) -> (SelectedPath, &'static str) {
    let e = EffectivePaths::from_inputs(
        state,
        cfg,
        PathInputs {
            workload,
            tb_available: true,
            remote_available: true,
            spare_capacity_tb: false,
        },
    );
    let (path, reason) = select_path_with_reason(e, workload);
    (path, selection_reason_label(reason))
}

fn run_client(client: &mut Client) {
    let workload = WorkloadClass::Interactive;
    let stream = 1;

    println!("1. Handshake über tb_local");
    let hello = HelloPayload {
        peer_id: *b"node-a..........",
        protocol_version: 1,
        features: 0,
    }
    .encode();
    let h = header(
        MsgType::Hello,
        0,
        0,
        workload,
        SelectedPath::TbLocal,
        &hello,
    );
    client.request(SelectedPath::TbLocal, &h, &hello);
    let neg = NegotiatePayload {
        peer_class: PeerClass::Hybrid,
        compression: 0,
        max_frame: MAX_FRAME,
    }
    .encode();
    let h = header(
        MsgType::Negotiate,
        0,
        0,
        workload,
        SelectedPath::TbLocal,
        &neg,
    );
    let (_, reply) = client.request(SelectedPath::TbLocal, &h, &neg);
    let agreed = NegotiatePayload::decode(&reply).expect("negotiate reply");
    client.set_max_frame(agreed.max_frame);
    println!(
        "  [a] Sitzung bereit, max_frame = {} Bytes",
        agreed.max_frame
    );

    let cfg = HysteresisConfig::default();
    let mut hysteresis = HysteresisState::default();
    let remote_ok = RemoteWindowMetrics {
        p99_rtt_ms: 3.0,
        retransmit_pct: 0.0,
    };

    println!("2. SEND auf gesundem Thunderbolt-Pfad");
    hysteresis.tick(
        &cfg,
        &TbWindowMetrics {
            p95_queue_delay_ms: 0.4,
            loss_pct: 0.0,
            link_flap_count: 0,
        },
        &remote_ok,
    );
    let (path, reason) = choose(&hysteresis, &cfg, workload);
    println!("  [a] Pfadwahl: {} ({reason})", path_label(path));
    let body = send_payload(0xA1, "prompt: hallo fabric");
    let h = header(MsgType::Send, stream, 1, workload, path, &body);
    let (ack, _) = client.request(path, &h, &body);
    println!("  [a] ACK seq {}", ack.ack_seq);

    println!("3. Retry desselben SEND (ACK gilt als verloren)");
    let mut retry = PathAwareRetry::default();
    let attempt = retry.next(true);
    let retry_path = path_for_retry(path, attempt, SelectedPath::RemoteTcp);
    client.metrics.inc(
        metrics::RETRY_TOTAL,
        &[
            ("peer", "node-a"),
            ("attempt", "same_path"),
            ("path", path_label(retry_path)),
        ],
        1,
    );
    let (ack, _) = client.request(retry_path, &h, &body);
    println!(
        "  [a] ACK seq {} über {}",
        ack.ack_seq,
        path_label(retry_path)
    );

    println!("4. Thunderbolt wird instabil (5 % Verlust)");
    hysteresis.tick(
        &cfg,
        &TbWindowMetrics {
            p95_queue_delay_ms: 0.4,
            loss_pct: 5.0,
            link_flap_count: 0,
        },
        &remote_ok,
    );
    let (new_path, reason) = choose(&hysteresis, &cfg, workload);
    println!("  [a] Pfadwahl: {} ({reason})", path_label(new_path));
    let mut limiter = StreamPathSwitchLimiter::default();
    if new_path != path && limiter.try_record_switch(4, 20) {
        client.metrics.inc(
            metrics::PATH_SWITCH_TOTAL,
            &[("peer", "node-a"), ("reason", reason)],
            1,
        );
        let note = reason.as_bytes();
        let h = header(
            MsgType::PathSwitchNotice,
            stream,
            0,
            workload,
            new_path,
            note,
        );
        client.notify(new_path, &h, note);
    }
    let body = send_payload(0xA2, "prompt: weiter über tcp");
    let h = header(MsgType::Send, stream, 2, workload, new_path, &body);
    let (ack, _) = client.request(new_path, &h, &body);
    println!(
        "  [a] ACK seq {} über {}",
        ack.ack_seq,
        path_label(new_path)
    );
}

// ---------------------------------------------------------------------------

fn serve_metrics(metrics: &Metrics) {
    let listener = TcpListener::bind(METRICS_ADDR).expect("metrics port belegt");
    println!("\n/metrics läuft auf http://{METRICS_ADDR}/metrics (Strg+C beendet)");
    for conn in listener.incoming() {
        let Ok(mut conn) = conn else { continue };
        let mut req = [0u8; 1024];
        let _ = conn.read(&mut req);
        let body = metrics.render();
        let _ = write!(
            conn,
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain; version=0.0.4\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
    }
}

fn main() {
    let serve = std::env::args().any(|a| a == "--serve-metrics");
    let metrics = Arc::new(Metrics::default());

    let (tb_a, tb_b) = MemoryTransport::pair();
    let listener = TcpListener::bind("127.0.0.1:0").expect("tcp bind");
    let remote_a = TcpStream::connect(listener.local_addr().unwrap()).expect("tcp connect");
    let (remote_b, _) = listener.accept().expect("tcp accept");

    let state = Arc::new(Mutex::new(ServerState {
        phase: SessionPhase::Idle,
        inbound: InboundStreamState::default(),
        idempotency: IdempotencyCache::new(1024),
    }));
    let server_tb = {
        let (state, metrics) = (state.clone(), metrics.clone());
        thread::spawn(move || serve_path(tb_b, SelectedPath::TbLocal, state, metrics))
    };
    let server_remote = {
        let (state, metrics) = (state.clone(), metrics.clone());
        thread::spawn(move || {
            serve_path(
                TcpTransport { stream: remote_b },
                SelectedPath::RemoteTcp,
                state,
                metrics,
            )
        })
    };

    let mut client = Client {
        dual: DualPathTransport {
            tb: tb_a,
            remote: TcpTransport { stream: remote_a },
        },
        tb_reader: FrameReader::new(DEFAULT_MAX_TOTAL_FRAME),
        remote_reader: FrameReader::new(DEFAULT_MAX_TOTAL_FRAME),
        metrics: metrics.clone(),
    };
    run_client(&mut client);
    drop(client);
    server_tb.join().unwrap();
    server_remote.join().unwrap();

    println!("\nMetriken:\n{}", metrics.render());
    if serve {
        serve_metrics(&metrics);
    }
}
