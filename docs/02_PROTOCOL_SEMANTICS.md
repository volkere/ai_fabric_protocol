# Protokollsemantik v1 (transportagnostisch)

## Nachrichtenklassen

1. **Control Plane:** `HELLO`, `NEGOTIATE`, `LINK_PROBE`, `HEARTBEAT`, `CANCEL`, `PATH_HINT`, `PATH_SWITCH_NOTICE`
2. **Data Plane:** `SEND`, `SEND_PART`
3. **Zuverlässigkeit:** `ACK`, `NACK`, `CREDIT_UPDATE`

## Capability-Negotiation (NEGOTIATE)

- `peerClass`: `tbOnly` | `remoteOnly` | `hybrid` — muss zwischen Peers **kompatibel** sein (siehe `PeerClass::compatible_with`).
- Kompression, Max-Frame-Größe, optionale Features: in `NegotiatePayload` / Erweiterungen für v2.

## Delivery

- **At-least-once**; Duplikate über `seq` pro `stream_id` und **Idempotency-Key** im SEND-Payload erkennbar.
- Empfänger: nur `seq > last_acked` akzeptieren (Resume).

## PathSelector (Kurz)

- `workloadClass` steuert Default-Pfad (`interactive`/`streaming` → TB; `batch`/`replication` → Remote).
- Effektiver Pfad hängt von TB/Remote-Gesundheit + Hysterese ab.
- Jeder dokumentierte Pfadwechsel: `PATH_SWITCH_NOTICE` + optional `selection_reason` im Metadaten-Layer.
- Implementierung: `path_selector::select_path` und `path_policy::select_path_with_reason` (Telemetrie-Enum `SelectionReason`) im Crate.

## Reihenfolge (Handshake)

1. Transport aufbauen (TLS/mTLS — Betriebskonfiguration).
2. `HELLO` / Antwort.
3. `NEGOTIATE` — einigter `max_frame`, `peer_class`.
4. Optional `LINK_PROBE` pro physischem Pfad.
5. `CREDIT_UPDATE` periodisch / bei Bedarf.
6. `SEND`/`ACK`/`NACK` im Betrieb.
