# wire-format und kompatibilität v1

## länge-präfixiertes framing (`wire`-modul)

auf dem byte-strom (nach tls, falls genutzt):

1. **u32 le `total_len`**: gesamtlänge **eines** logischen frames = `32 + payload_len` (header + payload).
2. **32 byte** `FrameHeaderV1` (little endian, crc32 über die ersten 28 bytes des headers).
3. **`payload_len` bytes** nutzlast (kann 0 sein).

`total_len` muss mit `header.payload_len` + `FRAME_HEADER_SIZE` übereinstimmen, sonst `WireError::LengthMismatch`. ein `total_len` unter 32 ergibt `WireError::TotalLenBelowHeader`.

auf einem byte-strom setzt `FrameReader` die frames aus teilstücken zusammen. `total_len` wird gegen die obergrenze geprüft, bevor die payload eintrifft. nach einem fehler ist die rahmung verloren; die verbindung wird geschlossen.

## strikte v1-prüfung

`FrameHeaderV1::decode` prüft nur struktur (crc, version, `header_len`). `validate_v1` prüft danach `msgType`, `workloadClass`, `selectedPath`, `errorCode` gegen die bekannten werte und `reserved == 0`. `HeaderValidationError::error_code` liefert den code für den `NACK`: unbekannter `msgType` und `reserved != 0` → `ERR_UNSUPPORTED_FEATURE`, sonst `ERR_INVALID_FRAME`.

## kompatibilität v1 → v2

- **unbekannte `msgType`:** empfänger antwortet mit `ERR_UNSUPPORTED_FEATURE` oder verwirft stille — betrieb entscheidet; referenz: strikter modus = nack.
- **felder erweitern:** nur über neue `msgType` oder tlv-payload nach dem festen präfix; header-version `version != 1` → `ERR_UNSUPPORTED_VERSION`.
- **`reserved`:** muss 0 sein in v1 (empfänger kann non-zero als v2-hinweis akzeptieren, sobald spezifiziert).

## maximalgröße

nach `NEGOTIATE.max_frame` darf `total_len` diese obergrenze nicht überschreiten (decoder-prüfung).
