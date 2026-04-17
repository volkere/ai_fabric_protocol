# Wire-Format und Kompatibilität v1

## Länge-präfixiertes Framing (`wire`-Modul)

Auf dem Byte-Strom (nach TLS, falls genutzt):

1. **u32 LE `total_len`**: Gesamtlänge **eines** logischen Frames = `32 + payload_len` (Header + Payload).
2. **32 Byte** `FrameHeaderV1` (Little Endian, CRC32 über die ersten 28 Bytes des Headers).
3. **`payload_len` Bytes** Nutzlast (kann 0 sein).

`total_len` muss mit `header.payload_len` + `FRAME_HEADER_SIZE` übereinstimmen, sonst `WireError::LengthMismatch`.

## Kompatibilität v1 → v2

- **Unbekannte `msgType`:** Empfänger antwortet mit `ERR_UNSUPPORTED_FEATURE` oder verwirft stille — Betrieb entscheidet; Referenz: strikter Modus = NACK.
- **Felder erweitern:** nur über neue `msgType` oder TLV-Payload nach dem festen Präfix; Header-Version `version != 1` → `ERR_UNSUPPORTED_VERSION`.
- **`reserved`:** muss 0 sein in v1 (Empfänger kann non-zero als v2-Hinweis akzeptieren, sobald spezifiziert).

## Maximalgröße

Nach `NEGOTIATE.max_frame` darf `total_len` diese Obergrenze nicht überschreiten (Decoder-Prüfung).
