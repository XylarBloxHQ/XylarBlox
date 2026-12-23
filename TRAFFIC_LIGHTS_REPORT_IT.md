# Leggibilità Mac Tahoe e controlli finestra

I controlli grandi generati da HeaderBar sono stati disattivati su entrambi i lati. Il nuovo componente condiviso window_controls.rs presenta tre cerchi compatti rossi, gialli e verdi a sinistra. Le azioni chiamano GtkWindow.close, minimize e maximize/unmaximize. I controlli hanno nomi accessibili, tooltip, focus da tastiera e simboli al passaggio del puntatore.

La correzione della leggibilità riguarda l'intero tema Mac Tahoe. I selettori originali Monochrome per titoli, descrizioni e stati disabilitati avevano priorità maggiore di alcuni nuovi selettori. Inoltre gli stili del toolkit attenuavano i controlli disabilitati. Ora i testi sono neri, le superfici di Servers e Settings sono più opache e l'attenuazione CSS è disattivata nel tema. La sensibilità delle azioni continua a essere gestita dal backend. Il pulsante principale è stato schiarito per ospitare il testo nero richiesto.

GlassLens applica il profilo convesso dell'HTML al campionamento dello sfondo interno generato dall'app. La deformazione usa la distanza dal bordo arrotondato, è nulla al centro e aumenta vicino al bordo. Una texture viene mantenuta in cache e rigenerata quando cambiano geometria o tema. Il wrapper viene usato per la navigazione e il selettore Roblox/Studio. Il calcolo è su CPU, con composizione GSK. Non campiona il desktop o altri widget e non replica l'intera composizione SVG del browser.

Le modifiche riprendono il riferimento HTML e incorporano le richieste successive sui controlli e sul testo. La corrispondenza pixel per pixel con macOS o con il browser non è certificata. In particolare il verde gestisce l'ingrandimento/ripristino della finestra tramite GTK e non implementa il menu nativo macOS di gestione delle finestre.

## Verifiche

- cargo check su Linux.
- Clippy --all-targets con -D warnings su Linux.
- 127 test superati e un test Rosemary opzionale ignorato.
- Test del profilo della lente con centro stabile e spostamento simmetrico dei bordi.
- Avvio isolato Xvfb/Cairo e cambio tema con persistenza.
- Schermate Home, Servers, Settings e Noctalia acquisite e ispezionate dopo le correzioni.
- Le schermate finali sono in target/theme-reference/mac_tahoe-home-switched.png, mac_tahoe-servers-switched.png e mac_tahoe-settings-switched.png.

L'avvio e i comportamenti di gestione finestra su macOS Intel, Apple Silicon e Windows richiedono ancora prove sui rispettivi sistemi. Le cross-build e i pacchetti sono registrati in target/traffic-*.log. Le build native conservano warning per porzioni del codice condiviso usate solo da Linux.

## File

Nuovi src/components/window_controls.rs, src/components/glass_lens.rs e src/styles/window_controls.css. Aggiornati components.rs, components/glass.rs, shell.rs, theme.rs, pages/home/mod.rs, pages/servers/mod.rs, styles/mac_tahoe.css e styles/noctalia.css. Checkpoint precedente in target/checkpoints/before-traffic-lights.tgz.

La verifica finale ha confermato il testo nero nelle schermate Servers e Settings, incluse descrizioni e voci disabilitate. Le variabili CSS disabled-opacity e dim-opacity sono impostate a 1 solo nel tema Mac Tahoe. Dialoghi e tooltip usano superfici chiare per il testo nero.

Un test di input su un display Xvfb isolato ha premuto il controllo rosso e verificato la chiusura dell'applicazione di test in 0,842 secondi, prima del timer automatico. I controlli giallo e verde richiedono ancora verifica con un window manager e sui sistemi nativi.

Tutti e tre gli ZIP finali hanno superato la verifica CRC e contengono le nuove regole di testo, il componente GlassLens e i controlli compatti.
