# mcp-server und dieses fabric

ein mcp-server spricht json-rpc (tools, resources, prompts) auf seinem eigenen kanal, lokal meist stdio oder http. er ersetzt `FabricTransport` nicht. `ki-fabric-protocol` bleibt bei header, pfadwahl und frames. die json-rpc-nachricht ist payload in `SEND` / `SEND_PART`, wenn sie einen anderen knoten erreichen muss.

```text
mcp-client (z. b. cursor)          LanguageModelSession
        │                                    │
        ▼                                    ▼
mcp-server vor dem cluster          LanguageModelExecutor
        │                                    │
        │                            ┌───────┴────────┐
        │                            ▼                ▼
        │                   mcp-server auf      rust-adapter
        │                   einem peer               │
        │                            │               │
        └────────────┬───────────────┘               │
                     ▼                               │
              rust-adapter ◄─────────────────────────┘
                     │
                     ▼
            ki-fabric-protocol
```

## zwei stellen, eine übersetzung

**mcp-server vor dem cluster.** cursor oder ein anderer host ruft tools wie inferenz oder pfadstatus auf. dieser prozess ist der client des rust-adapters aus `docs/04_ADAPTERS_EXO_KNUT.md`. er baut `HELLO` / `NEGOTIATE` auf, kodiert die anfrage mit `encode_frame` und streamt token aus `SEND` zurück in die mcp-tool-antwort. foundation models bleibt für die swift-app zuständig, wie in `docs/07_FOUNDATION_MODELS.md`. der mcp-server ist der eingang für clients, die keine `LanguageModelSession` haben.

**mcp-server als werkzeug des modells.** während `respond` ein tool verlangt, ruft der executor einen mcp-server auf. liegt der server auf demselben mac, bleibt der aufruf lokal (stdio oder loopback). liegt er auf einem anderen knoten, packt der executor die json-rpc-nachricht in einen frame. `WorkloadClass::Interactive` wählt standardmäßig `TbLocal`. die antwort kommt als `SEND` zurück und wird zum tool-ergebnis der session. der peer-prozess spricht mcp nur lokal. die thunderbolt-strecke sieht nur fabric-frames.

## was sich am protokoll ändert

nichts im crate. es gibt keinen mcp-nachrichtentyp neben `MsgType`. tool-aufrufe sind nutzdaten mit idempotenz über `IdempotencyCache`, damit ein wiederholtes `SEND` dasselbe tool nicht zweimal ausführt. große resource-inhalte nutzen `WorkloadClass::Batch` und damit `RemoteTcp`. credits bleiben pro pfad getrennt.

mtls und die peer-id bleiben vor dem ersten frame, wie beim adapter. ein mcp-server auf einem peer startet erst nach der bestehenden leitung. er öffnet thunderbolt nicht selbst.

## grenze

der server ist ein prozess neben dem adapter, analog zum swift-provider. dieses repository enthält ihn nicht. `RuntimeId` bleibt eine markierung.
