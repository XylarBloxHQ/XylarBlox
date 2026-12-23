# Test XylarBlox su Mac Intel e Apple Silicon

Eseguire la stessa procedura su un Mac Intel e un Mac Apple Silicon. Registrare modello, chip, RAM, versione macOS, versione Roblox, risoluzione e frequenza del monitor.

## 1. Pacchetto e avvio

Usare XylarBlox-macOS-x86_64.zip su Intel e XylarBlox-macOS-arm64.zip su Apple Silicon. Le build attuali richiedono macOS 15 o successivo. Estrarre lo ZIP prima di aprire l'app.

Provare su un Mac senza GTK/Homebrew installato, se disponibile. Il pacchetto contiene le proprie librerie. L'avvio deve riuscire senza errori dyld relativi a GTK o libadwaita. Se macOS richiede una conferma, usare il normale comando Apri dal menu contestuale dell'app.

Per leggere l'architettura dal Terminale, adattando il percorso alla cartella estratta:

```sh
file "/percorso/XylarBlox.app/Contents/MacOS/xylarblox"
otool -L "/percorso/XylarBlox.app/Contents/MacOS/xylarblox"
"/percorso/XylarBlox.app/Contents/MacOS/xylarblox" > "$TMPDIR/xylarblox-test.log" 2>&1
```

Il primo comando deve indicare x86_64 su Intel oppure arm64 su Apple Silicon. I collegamenti non di sistema devono puntare alle Frameworks del bundle. Conservare il log se l'app si chiude.

## 2. Layout e navigazione

Controllare Home, Servers e Settings. In Home devono comparire Roblox e Studio con logo, titolo, stato, pulsante log e avvio. In Settings verificare sidebar General e Roblox. La pagina Roblox deve usare gruppi e controlli dello stesso layout Linux.

Su Mac devono essere assenti comandi Flatpak, selezione del runner Linux, variabili Vulkan/Linux, MangoHud e impostazioni dei driver Linux.

Ridimensionare la finestra fino al minimo utilizzabile. Provare schermo Retina, scaling differenti, fullscreen, uscita da fullscreen e spostamento tra monitor. Controllare testi tagliati, pulsanti sovrapposti, scorrimento e focus da tastiera.

## 3. Temi e accessibilità

Monochrome deve essere il valore predefinito. In General scegliere Mac Tahoe, passare più volte tra Home, Servers e Settings, tornare a Monochrome e riavviare l'app. Il tema scelto deve persistere.

In Mac Tahoe verificare superfici traslucide, bordi, ombre, pannello Home e highlight al movimento del puntatore. Lasciare la finestra ferma per 30 secondi e controllare che non compaiano movimenti autonomi.

Provare anche Noctalia. Su Mac Tahoe le scritte devono essere nere e il menu del tema deve avere una superficie chiara leggibile. Passando sul pulsante Play abilitato, sfondo nero e testo/icona bianchi devono comparire con una transizione breve. Allontanando il puntatore deve tornare lo stato normale. Il pulsante disabilitato e l'azione Stop non devono ricevere lo stesso effetto. Controllare anche il focus con Tab e Riduci movimento.

Provare i tre controlli compatti a sinistra: rosso chiude la finestra, giallo minimizza, verde ingrandisce/ripristina. Non devono comparire i vecchi controlli grandi a destra. Il verde usa l'azione GTK di ingrandimento: non è una replica del menu nativo macOS o della gestione Spaces.

Il materiale usa uno sfondo interno generato e memorizzato in cache. Il blur usa GSK. La deformazione dello sfondo è calcolata su CPU. Lo sfondo del desktop e altre finestre non vengono campionati.

Attivare Riduci movimento nelle impostazioni di accessibilità macOS e ripetere cambio tema e navigazione. Le transizioni devono rispettare l'impostazione GTK se esposta dal backend macOS. Verificare anche la leggibilità con contrasto aumentato. L'integrazione delle preferenze macOS con GTK richiede questo controllo sul Mac reale.

## 4. Player e Studio

Con Roblox installato, avviare Player e Studio dai rispettivi pulsanti. Verificare il rilevamento di un processo già aperto e della sua chiusura. Il rilevamento viene aggiornato circa ogni tre secondi quando la finestra di XylarBlox è visibile e attiva.

In Servers provare un ID esperienza valido e un collegamento roblox.com/games. Un valore non valido deve mostrare lo stato di errore. Verificare che il protocollo Roblox apra il client previsto. La cronologia mostra i dati già presenti, mentre l'acquisizione automatica delle sessioni native non è ancora implementata.

## 5. Impostazioni e FPS reali

Aprire Roblox almeno una volta per creare GlobalBasicSettings. Chiudere Player. In XylarBlox aprire Settings → Roblox → Graphics and display e scegliere 120 FPS. Verificare anche 60, 144, 165 e 240 quando la versione Roblox li accetta.

Per ogni valore:
1. Salvare con Player chiuso.
2. Avviare la stessa esperienza con identica scena, risoluzione e qualità grafica.
3. Attivare le statistiche prestazioni nel menu Roblox.
4. Attendere 30 secondi di riscaldamento e osservare almeno 60 secondi.
5. Registrare FPS effettivi, frame time disponibili, scatti e tearing.
6. Chiudere Player e controllare che l'impostazione rimanga leggibile in XylarBlox.

Ripetere su Intel e Apple Silicon e per i monitor disponibili a 60/120/144/165/240 Hz. La frequenza del display è mostrata separatamente in General → Displays. Collegare/scollegare un display e cambiare frequenza per verificare l'aggiornamento.

Se il gioco rimane a 60 FPS, registrare il valore selezionato, gli FPS osservati, monitor, chip, versione macOS e Roblox. Un valore salvato nell'XML non prova che il client lo applichi. La riparazione definitiva del limite nativo macOS resta da determinare con queste misure.

Con Player aperto provare a cambiare FPS. Il salvataggio deve essere bloccato o mostrare un messaggio, senza sovrascrivere il file in uso.

Con Player chiuso cambiare un'impostazione, passare rapidamente tra General e Roblox e tornare al controllo modificato. La UI deve restare reattiva e mostrare il valore salvato, anche dopo il riavvio. Ripetere con FPS, volume e qualità grafica. Verificare che una lettura precedente non ripristini un valore vecchio. Se il salvataggio fallisce, il messaggio deve essere leggibile e il controllo deve mostrare il valore effettivo del file.

## 6. Risorse e stabilità

In Monitoraggio Attività controllare XylarBlox e Roblox separatamente. Per entrambi i temi osservare CPU e memoria con finestra ferma, durante navigazione e con finestra minimizzata. Confrontare sempre la stessa scena e attendere che l'inizializzazione termini.

Eseguire una sessione di gioco di almeno 30 minuti. Verificare l'assenza di crash, crescita continua della memoria e blocchi dell'interfaccia. Non attribuire variazioni degli FPS al launcher senza ripetizioni nelle stesse condizioni.

## Risultati da riportare

| Mac/chip | macOS | Roblox | Monitor/Hz | Tema | FPS richiesti | FPS osservati | CPU/RAM launcher | Esito |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| | | | | | | | | |

In caso di crash allegare il rapporto di Console e il log di avvio. Per un problema visivo indicare pagina, tema, scaling e azione che lo riproduce. Per il limite FPS inviare una schermata delle statistiche Roblox e il valore scelto in XylarBlox.
