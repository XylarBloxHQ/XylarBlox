# UI condivisa e materiali Mac Tahoe

## Modifiche implementate

Home e i relativi componenti client_page, status_label, playtime_label e logs_button sono ora condivisi tra Linux, macOS e Windows. Il pulsante di avvio chiama il backend della piattaforma. Linux mantiene il proprio ciclo di installazione, esecuzione e arresto Rosemary. I target nativi aprono Player e Studio installati.

Servers usa gli stessi componenti di navigazione, ingresso tramite ID/link e cronologia. Il backend nativo apre i protocolli Roblox, valida gli identificatori di server e legge la cronologia già salvata. La raccolta automatica delle sessioni native resta da implementare. L'opzione regione RoValra, già disabilitata su Linux, è esclusa dai target nativi.

La pagina Roblox delle impostazioni, compresi gruppi, selettori e campo FPS personalizzato, usa gli stessi file sorgente su tutte le piattaforme. La cornice con sidebar e separatore è implementata una volta in shell.rs. Le pagine specifiche del runtime Linux rimangono compilate solo su Linux. Le pagine General native espongono tema e display. Mods, VR, integrazioni Linux e gestione runtime rimangono disponibili nell'interfaccia Linux.

AppState e la persistenza TOML sono condivisi. Il precedente native-theme.json viene importato quando manca un tema nel config.toml. I nomi legacy grid e adwaita vengono migrati a Monochrome.

Il backend nativo esegue scritture e controllo processi fuori dal thread UI, blocca salvataggi concorrenti e rilegge l'XML prima di riabilitare le righe. Le verifiche processi avvengono circa ogni tre secondi quando la finestra è visibile e attiva, senza worker sovrapposti. Gli aggiornamenti dello stato avvengono solo quando il valore cambia. L'apertura di Roblox resta affidata al sistema operativo. Il launcher non termina processi avviati esternamente.

## Materiali grafici

Il modulo components/glass.rs implementa il fondale Mac Tahoe attraverso GTK Snapshot/GSK. Una texture RGBA 256×256 viene generata su CPU e conservata per la vita del widget. La trasformazione delle coordinate campiona la scena generata con una deformazione ai bordi. Il renderer GSK compone texture, blur, maschera arrotondata, strato luminoso e bordo. L'highlight segue gli eventi del puntatore, senza timer di animazione permanente.

La texture occupa 262144 byte di pixel prima degli eventuali costi interni del toolkit. È un conteggio delle dimensioni della risorsa, non una misura del consumo totale di RAM o GPU. Con Cairo il blur usa il fallback software del renderer. Con backend GSK accelerati l'esecuzione effettiva dipende da GTK e dai driver.

Il materiale del pannello Home aggiunge traslucenza, gradiente, bordo interno e ombra. Monochrome mantiene pulsanti bianchi e il proprio sfondo. Il codice del page fade è condiviso e rispetta GTK enable-animations. Il provider CSS segue anche le modifiche a questa impostazione.

La deformazione ottica riguarda esclusivamente la scena generata dall'app. Non sono implementati campionamento del desktop, rifrazione di altri widget o finestre, shader WGSL, morphing geometrico o illuminazione ricavata da contenuti esterni. Il tema resta un'implementazione GSK con fallback, e la richiesta di un motore Liquid Glass completo con tali effetti rimane parzialmente soddisfatta.

## Verifiche eseguite

- cargo check su Linux.
- cargo clippy --all-targets -- -D warnings su Linux.
- cargo test --release con 126 test superati e un test Rosemary opzionale ignorato.
- Build release Linux, macOS x86_64, macOS ARM64 e Windows x64.
- Avvio Linux in Xvfb isolato con renderer Cairo.
- Cambio Monochrome → Mac Tahoe e Mac Tahoe → Monochrome tramite il normale setter AppState.
- Verifica del valore salvato in config.toml dopo la chiusura.
- Cattura e ispezione delle schermate di Home e Settings.
- Verifica della chiusura delle dipendenze, dell'architettura e dei dati runtime dei bundle macOS.
- Firma ad-hoc dei bundle macOS. Intel contiene 43 librerie, ARM64 ne contiene 48.

Le cross-build native producono warning relativi ad API condivise usate solo da Linux. Clippy nativo e prove runtime sui sistemi nativi restano da eseguire. Il test grafico isolato ha rilevato avvisi del bus di accessibilità, mentre avvio, cambio tema e acquisizione schermate sono riusciti.

I log sono salvati in target/shared-ui-*.log, target/shared-package-*.log e target/shared-ui-smoke/. I checkpoint precedenti sono in target/checkpoints/.

## FPS e verifiche hardware

Il percorso Linux configura Rosemary come descritto in AUDIT_REPORT.md. I precedenti risultati sui display-link misuravano i callback del runtime e non gli FPS di gioco.

Il client macOS nativo legge FramerateCap dal proprio XML. Nessun test eseguito qui dimostra che tutte le versioni Roblox onorino ogni limite richiesto. Il limite di 60 FPS su Intel e Apple Silicon rimane da diagnosticare con misure reali. Non sono stati prodotti benchmark prima/dopo di FPS, CPU, GPU o frame time.

MAC_TESTS_IT.md contiene la procedura da eseguire separatamente sui due tipi di Mac, inclusi avvio senza Homebrew, temi, persistenza, display, Player/Studio, risorse e FPS osservati.

## Output

I pacchetti sono in target/dist:
- XylarBlox-macOS-x86_64.zip
- XylarBlox-macOS-arm64.zip
- XylarBlox-Windows-x64.zip

I pacchetti macOS contengono GTK e libadwaita e richiedono macOS 15+. Le firme sono ad-hoc e l'app non è notarizzata.
