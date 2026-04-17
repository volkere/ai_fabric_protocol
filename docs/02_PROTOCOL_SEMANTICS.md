# protokollsemantik v1 (transportagnostisch)

## nachrichtenklassen

1. **control plane:** `HELLO`, `NEGOTIATE`, `LINK_PROBE`, `HEARTBEAT`, `CANCEL`, `PATH_HINT`, `PATH_SWITCH_NOTICE`
2. **data plane:** `SEND`, `SEND_PART`
3. **zuverlässigkeit:** `ACK`, `NACK`, `CREDIT_UPDATE`

## capability-negotiation (negotiate)

- `peerClass`: `tbOnly` | `remoteOnly` | `hybrid` — muss zwischen peers **kompatibel** sein (siehe `PeerClass::compatible_with`).
- kompression, max-frame-größe, optionale features: in `NegotiatePayload` / erweiterungen für v2.

## delivery

- **at-least-once**; duplikate über `seq` pro `stream_id` und **idempotency-key** im send-payload erkennbar.
- empfänger: nur `seq > last_acked` akzeptieren (resume).

## pathselector (kurz)

- `workloadClass` steuert default-pfad (`interactive`/`streaming` → tb; `batch`/`replication` → remote).
- effektiver pfad hängt von tb/remote-gesundheit + hysterese ab.
- jeder dokumentierte pfadwechsel: `PATH_SWITCH_NOTICE` + optional `selection_reason` im metadaten-layer.
- implementierung: `path_selector::select_path` und `path_policy::select_path_with_reason` (telemetrie-enum `SelectionReason`) im crate.

## reihenfolge (handshake)

1. transport aufbauen (tls/mtls — betriebskonfiguration).
2. `HELLO` / antwort.
3. `NEGOTIATE` — einigter `max_frame`, `peer_class`.
4. optional `LINK_PROBE` pro physischem pfad.
5. `CREDIT_UPDATE` periodisch / bei bedarf.
6. `SEND`/`ACK`/`NACK` im betrieb.
