# Temi Noctalia e Mac Tahoe

Noctalia è un nuovo tema selezionabile in Settings → General → App theme. Usa il fondale scuro dell'immagine fornita, pulsanti neri con testo chiaro e nasconde i controlli di finestra su entrambi i lati della barra. I controlli tornano visibili passando a Monochrome o Mac Tahoe. L'impostazione è salvata nel config.toml esistente.

Mac Tahoe è stato ridisegnato sul riferimento HTML fornito. Sono stati ripresi il fondale grigio chiaro, la griglia con passo 74 px, i selettori a capsula, i controlli arrotondati, i colori del testo, la dimensione del titolo, l'allineamento del contenuto e il pulsante principale scuro. Il vecchio pannello centrale aggiuntivo è stato rimosso da questo tema.

Il file HTML è stato letto come riferimento grafico. La sua copia diagnostica e il rendering Firefox sono in target/theme-reference/. L'app continua a usare GTK/GSK, senza eseguire quell'HTML a runtime.

## Limiti di fedeltà

Il filtro SVG feDisplacementMap del riferimento HTML viene applicato dal suo script solo sui browser Chromium. Questa implementazione GTK non riproduce quel filtro dietro ai singoli controlli. Font, icone di sistema, metriche native, transizioni e composizione possono differire tra piattaforme. La corrispondenza pixel per pixel 1:1 non è stata ottenuta o certificata.

Il fondale chiaro e la griglia sono disegnati da GSK. Il cambio tema invalida la texture memorizzata per evitare di riutilizzare i colori di un tema precedente. I widget e le azioni restano quelli dell'applicazione.

## Verifiche

Sono stati eseguiti Clippy Linux con -D warnings, 126 test e la build release Linux. Un test opzionale Rosemary resta ignorato.

Il test grafico su Xvfb ha cambiato Monochrome → Mac Tahoe → Noctalia, verificato il valore salvato e acquisito le schermate. I file sono target/theme-reference/mac_tahoe-switched.png e noctalia-switched.png. Il rendering dell'HTML è html.png.

Il controllo della zona in alto a destra della schermata Noctalia verifica l'assenza dei precedenti controlli bianchi. Restano da verificare sul Mac reale i controlli della finestra, la leggibilità con Retina e il cambio tema durante ridimensionamento.

## File modificati

src/theme.rs, src/state.rs, src/smoke.rs, src/shell.rs, src/components/header.rs, src/components/glass.rs, src/xylarblox.rs, src/native.rs, src/styles/mac_tahoe.css e il nuovo src/styles/noctalia.css. Il checkpoint precedente è target/checkpoints/before-noctalia.tgz.

Gli ZIP rigenerati vengono salvati in target/dist con gli stessi nomi delle build precedenti.
