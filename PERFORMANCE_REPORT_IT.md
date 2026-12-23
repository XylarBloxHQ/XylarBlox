# Ottimizzazioni verificate — 13 dicembre 2026

Questa sessione riduce il lavoro di XylarBlox durante l'esecuzione di Roblox e nella pagina delle sue impostazioni. Non misura un aumento degli FPS del gioco. Le modifiche non applicano nuovi FastFlags, patch al client o cambiamenti globali alla sincronizzazione.

## Cause e interventi

### Lettura dei log Linux

Il lettore copiava le righe complete in un nuovo Vec e poi in una String. Ora trasferisce la proprietà del buffer UTF-8 alla String; copia soltanto l'eventuale coda incompleta. I byte non validi conservano la conversione sostitutiva precedente. Le righe frammentate, i caratteri Unicode tra letture e l'ultima riga senza newline vengono conservati.

Il canale resta limitato a 32 messaggi e il raggruppamento UI resta limitato a 32 messaggi per aggiornamento. Il controllo del file ogni 200 ms e la conservazione del log completo in memoria restano invariati: questa modifica non risolve la crescita della memoria nelle sessioni che producono log molto grandi.

### Impostazioni Roblox condivise su tutte le piattaforme

La proprietà GLib RobloxSettings clonava l'intero BTreeMap, incluse tutte le chiavi String, ogni volta che un controllo leggeva un valore. I controlli della pagina delle impostazioni ripetevano questa operazione indipendentemente.

La mappa ora usa Arc ed è condivisa in sola lettura. I lavoratori possono trasferirla tra thread e i controlli mantengono snapshot coerenti. I caricamenti successivi creano una nuova mappa. Il parser, i valori, il formato XML e la scrittura atomica mantengono il comportamento precedente.

### Discord su Linux

- La presenza non viene ricostruita per i normali messaggi di log privi di eventi pertinenti.
- Una sessione può avere una sola richiesta dei dettagli in corso. Eventi contemporanei non avviano altri lavoratori HTTP per la stessa sessione.
- Ogni sessione possiede un'identità distinta. Le risposte tardive di dettagli e immagini di una sessione precedente vengono scartate, anche tornando allo stesso place ID.
- Il timer periodico non viene creato quando Discord è disattivato; viene rimosso alla disattivazione e ricreato una sola volta alla riattivazione.
- Il gioco corrente resta tracciato con Discord disattivato. Alla riattivazione vengono richiesti anche gli asset mancanti.

Le richieste HTTP già in corso non vengono annullate. I timeout HTTP esistenti restano applicati.

### Backend macOS e Windows

La ricerca e la lettura delle impostazioni vengono eseguite tramite gio::spawn_blocking. Dopo un salvataggio riuscito si legge il file una volta nel lavoratore, anziché due volte nel thread grafico. Un numero di revisione impedisce a una lettura precedente di sovrascrivere uno stato più recente. I valori invariati non generano nuove notifiche.

Su Windows tasklist riceve il filtro IMAGENAME eq Roblox*, riducendo l'output trasferito e analizzato. Il parser continua a richiedere i nomi esatti del Player e dello Studio. Il filtro non elimina l'enumerazione interna eseguita da Windows. La sintassi è documentata da [Microsoft](https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/tasklist).

Su macOS l'output PID di pgrep viene scartato. Il monitoraggio conserva l'intervallo di tre secondi, l'assenza di lavoratori sovrapposti e la sospensione delle verifiche quando la finestra non è visibile o attiva.

## Misure riproducibili

Rust 1.100.1, compilazione ottimizzata, dati sintetici, una esecuzione di riscaldamento e 11 misure alternate prima/dopo nello stesso processo. I tempi dipendono dall'host; non rappresentano tempi di frame, throughput del disco, RSS o un benchmark del gioco.

| Caso | Prima, mediana | Dopo, mediana | Byte complessivamente allocati prima/dopo |
| --- | ---: | ---: | ---: |
| 64 MiB log, righe 128 byte, letture 8192 byte | 18,206 ms | 3,701 ms | 134.225.920 / 67.108.864 |
| 64 MiB log, righe 127 byte tra letture | 18,662 ms | 3,971 ms | 134.242.304 / 68.139.072 |
| 1000 snapshot/letture, mappa sintetica di 512 impostazioni | 9,007 ms | 0,026 ms | Non misurati |

Nel primo caso le allocazioni passano da 16.385 a 8192. Nel secondo passano da 16.386 a 16.319: le code frammentate richiedono ancora allocazioni, ma sono molto più piccole. Il contatore include allocazioni/riallocazioni cumulative, non memoria residente o picco di memoria.

Il benchmark degli snapshot importa il tipo RobloxSettings di produzione e confronta clone/lettura/rilascio con il precedente clone della mappa. Non misura l'intera pagina GTK. Risultati grezzi in target/performance-audit/log-ingestion-results.txt e settings-snapshots-results.txt.

Da questa directory:

```sh
rustc --edition 2024 -O tests/performance/log_ingestion.rs -o target/performance-audit/log-ingestion-bench
target/performance-audit/log-ingestion-bench
cargo bench --locked -p xylarblox --bench settings_snapshots
```

## FPS e rendering

Il test d'integrazione tests/rosemary_cadence.sh usa il vero Rosemary e un programma Mach-O di prova, con prefisso e impostazioni creati sotto target. Scrive FramerateCap attraverso il backend e avvia il runtime con l'ambiente prodotto dal launcher.

| FramerateCap | Periodo riportato dal runtime | Callback misurate al secondo |
| --- | ---: | ---: |
| -1 | 16,6667 ms | 60,50 |
| 120 | 8,3333 ms | 120,50 |
| 144 | 6,9444 ms | 144,50 |

Questa verifica conferma il percorso configurazione → ambiente → CADisplayLink emulato su Linux. Non misura frame renderizzati o presentati da Roblox. Resta valida la causa individuata nell'audit precedente: Rosemary limita il display link alla frequenza esposta e usa 60 come fallback; il launcher ora trasmette la frequenza richiesta rispettando gli override espliciti. Questo non prova che ogni precedente sessione a 60 FPS avesse la stessa causa.

Il limite nativo Roblox su macOS Intel e Apple Silicon richiede ancora verifica sui due hardware. Non è stato dichiarato risolto. Non viene introdotta una nuova API di sblocco o una modifica arbitraria al client.

## Test e build

- cargo test --locked -p xylarblox: 137 superati, zero falliti, un test Rosemary opzionale ignorato nella suite ordinaria.
- Il test Rosemary opzionale è stato eseguito separatamente con esito positivo.
- cargo check --locked -p xylarblox: superato.
- cargo clippy --locked -p xylarblox --all-targets -- -D warnings: superato su Linux.
- Build release Linux, macOS x86_64, macOS arm64 e Windows x64: riuscite. Le build native conservano 34 warning relativi soprattutto al codice condiviso usato solo su Linux; non sono dichiarate Clippy-clean.
- ZIP finali: CRC validi per tutti e tre, dipendenze/architetture verificate anche dopo estrazione su entrambi i pacchetti Mac, eseguibile Windows identico all'ultima build. Hash in target/dist/SHA256SUMS. Windows si avvia da XylarBlox/bin/XylarBlox.exe dopo aver estratto l'intera cartella.
- cargo test --workspace --locked: bloccato dalla dipendenza di sistema javascriptcoregtk-6.0 del componente web-window. WebKitGTK 6 non è disponibile nell'ambiente di compilazione; il componente non è stato modificato.
- Avvio isolato Xvfb/Cairo, navigazione Home/Servers/Settings, cambio e persistenza dei temi, hover Play e apertura del menu dei temi: eseguiti. Le schermate sono sotto target/theme-reference e target/hover-test.
- Nell'ambiente Xvfb i servizi portal riportano assenza di Wayland/PipeWire/FUSE; è stato osservato anche un warning GDK gdk_frame_timings_submitted. I processi di prova terminano correttamente, ma non si dichiara un log grafico privo di warning né una validazione del frame pacing su GPU reale.

I test aggiunti verificano frammentazione/Unicode/EOF dei log, riuso del buffer, condivisione degli snapshot, deduplicazione delle richieste, rifiuto delle risposte di vecchie sessioni e ciclo di vita del timer Discord.

## File

Ispezionati i percorsi di avvio, configurazione FPS e rendering in backend/launch.rs, roblox_settings.rs e native.rs; i moduli live_log, discord_presence, discord_ipc, game_activity, game_details, server_history, server_location, background, cpu_limit, req_agent, performance e fast_flag_allowlist; AppState e le righe UI di pages/settings/roblox_settings; gli script di compilazione, confezionamento e prova. Il rapporto AUDIT_REPORT.md contiene la mappa architetturale precedente.

Modificati: Cargo.toml, src/backend.rs, src/backend/live_log.rs, src/backend/discord_presence.rs, src/backend/native.rs, src/native.rs, src/state/roblox_settings.rs, src/backend/roblox_settings/file.rs e MAC_TESTS_IT.md.

Nuovi: src/backend/log_buffer.rs, tests/performance/log_ingestion.rs, tests/performance/settings_snapshots.rs e questo rapporto. Checkpoint reversibili sotto target/checkpoints/before-log-discord-optimization.tgz, before-native-settings-optimization.tgz e before-settings-snapshots.tgz.

Il preset Ultra Performance già presente rimane opzionale e conserva le proprie impostazioni. Non è stato usato per attribuire miglioramenti prestazionali a questa sessione.

## Prova sul gioco reale

A Roblox chiuso, terminare la vecchia istanza di XylarBlox e avviare target/release/xylarblox, oppure estrarre il nuovo ZIP corrispondente al sistema. I pacchetti sono in target/dist; i due Mac richiedono macOS 15 o successivo e restano firmati ad hoc, senza notarizzazione.

Usare la stessa esperienza, server, posizione, risoluzione e qualità grafica. Attendere 30 secondi e registrare almeno 60 secondi di FPS/frame time dalle statistiche reali Roblox, con almeno tre ripetizioni. Confrontare separatamente CPU/RAM di XylarBlox e Roblox. Ripetere con Discord disattivato e attivo. Un aumento degli FPS va attribuito a queste modifiche soltanto se il confronto ripetuto lo conferma.

Su Mac seguire anche MAC_TESTS_IT.md, su Intel e Apple Silicon separatamente. Restano da verificare GPU/driver, Wayland e X11 reali, monitor multipli, stabilità prolungata, avvio nativo dei pacchetti e limite FPS del client macOS. Windows ARM64 non è stato compilato o validato.
