# foundation models und dieses fabric

das apple-ai-framework heißt foundation models (`FoundationModels`, ab macos 26; die provider-schnittstelle mit mlx ab macos 27). eine app spricht nur `LanguageModelSession`. dahinter kann das systemmodell, private cloud compute, mlx oder ein eigener provider stehen. dieses crate ist keiner dieser provider. es bleibt die rust-bibliothek für die frames zwischen den macs.

```text
swift-app (LanguageModelSession)
        │
        ├── SystemLanguageModel          ein apple-intelligence-gerät
        ├── MLXLanguageModel             mlx lokal auf einem mac
        └── Fabric-LanguageModel
                 │
                 ▼
        LanguageModelExecutor.respond
                 │
                 ▼
        rust-adapter (encode_frame, FabricTransport)
                 │
                 ▼
        ki-fabric-protocol
            ├── thunderbolt-mesh
            └── remote tcp+tls
```

## was das framework übernimmt

die app bleibt bei `session.respond`. guided generation, tool calling und token-streaming bleiben in foundation models. apple beschreibt den einstieg in „bring an llm provider to the foundation models framework“ (wwdc26): ein typ erfüllt `LanguageModel` (fähigkeiten und konfiguration), ein `LanguageModelExecutor` macht `prewarm` und `respond`. `MLXFoundationModels` macht das bereits für ein mlx-modell auf dem lokalen rechner. derselbe executor ist die stelle, an der ein cluster einspringt.

`SystemLanguageModel.default` läuft auf genau einem apple-intelligence-gerät. es öffnet kein thunderbolt und kennt `FrameHeaderV1` nicht. private cloud compute ist apples eigener fernweg und ist unabhängig von `SelectedPath::RemoteTcp`.

## was der executor mit diesem crate tut

`prewarm` baut die sitzung auf: mtls ist schon fertig, danach `HELLO`, `NEGOTIATE`, optional `LINK_PROBE`, wie in `docs/02_PROTOCOL_SEMANTICS.md`. `respond` übersetzt das session-transkript in payloads. der adapter aus `docs/04_ADAPTERS_EXO_KNUT.md` kodiert sie mit `encode_frame` und schickt sie über `DualPathTransport`. token kommen als `SEND` und `SEND_PART` zurück und werden an die session gestreamt.

die vorhandene pfadwahl passt auf die anfragearten:

- kurze antworten und token-streams nutzen `WorkloadClass::Interactive` und `WorkloadClass::Streaming`. default ist `TbLocal`.
- gewichte und große überträge nutzen `WorkloadClass::Batch` und `WorkloadClass::Replication`. default ist `RemoteTcp`.
- credits bleiben pro pfad getrennt, damit ein langsamer tcp-link die thunderbolt-queue nicht bremst.

mlx auf den einzelnen macs rechnet weiter lokal. das protokoll verteilt die anfrage und die token zwischen den knoten. exo oder knut bleiben die laufzeit, die `FabricTransport` auf der leitung implementiert. foundation models ersetzt diesen adapter nicht.

## grenze

keine änderung an `ki-fabric-protocol` ist dafür nötig. der provider ist ein swift-paket neben dem adapter. dieses repository enthält ihn nicht. `RuntimeId` bleibt eine markierung. der thunderbolt-treiber bleibt in der integrationsschicht, wie in `docs/01_SLO_AND_SCOPE.md`.
