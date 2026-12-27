//! The English of ReTzar's own texts, those the original game does not have:
//! the pages and hints it adds, its notices and its errors. Each pair is
//! the Italian text, exactly as written in the code, and its translation in
//! the American English of the original's release. `{}` stands for what the
//! code puts in; `{a}` and `{b}` are the two kingdoms of the cheat panel's
//! diplomacy page.
pub const ENGLISH: &[(&str, &str)] = &[
    // The settings (`menu/settings.rs`): tabs, groups and rows.
    ("Gioco", "Game"),
    ("Schermo", "Display"),
    ("Grafica", "Graphics"),
    ("Tasti", "Keys"),
    ("PARTITA", "GAME"),
    ("MAPPA", "MAP"),
    ("GIOCATORE", "PLAYER"),
    ("FINESTRA", "WINDOW"),
    ("INTERFACCIA", "INTERFACE"),
    ("IMMAGINE", "PICTURE"),
    ("VISUALE", "VIEW"),
    ("EVENTI E MAPPA", "EVENTS AND MAP"),
    ("FINESTRE", "WINDOWS"),
    ("Effetti sonori", "Sound effects"),
    ("Musica", "Music"),
    ("Voci delle unità", "Unit voices"),
    ("Suoni degli edifici", "Building sounds"),
    ("Suoni della natura", "Nature sounds"),
    ("Velocità del gioco", "Game speed"),
    ("Clima", "Weather"),
    ("Giorno e notte", "Day and night"),
    ("Velocità di scorrimento", "Scroll speed"),
    ("Scorrimento ai bordi", "Edge scrolling"),
    ("Nome sulle proprie unità", "Name over your units"),
    ("Lingua", "Language"),
    (
        "Ricorda le missioni raggiunte",
        "Remember the missions reached",
    ),
    ("Schermo intero", "Full screen"),
    ("Dimensioni della finestra", "Window size"),
    ("Fotogrammi al secondo", "Frames per second"),
    ("Scala", "Scale"),
    ("Pannello dei comandi", "Command panel"),
    ("Puntatore", "Pointer"),
    ("Testi sulla mappa", "Texts on the map"),
    ("Griglia di piazzamento", "Placement grid"),
    ("Colori a 24 bit", "24-bit colors"),
    ("Pixel della mappa", "Map pixels"),
    ("Effetto monitor CRT", "CRT monitor effect"),
    ("Testi in alta definizione", "High-definition texts"),
    ("Pacchetto HD", "HD pack"),
    ("Terreno HD", "HD terrain"),
    ("Luci notturne", "Night lights"),
    ("Bagliore di fuochi e magie", "Glow of fire and magic"),
    ("Nebbia morbida", "Soft fog"),
    ("Ambiente vivo", "Living world"),
    ("Zoom fluido", "Smooth zoom"),
    // Their choices and values.
    ("Pixel nitidi", "Sharp pixels"),
    ("Adatta allo schermo", "Fit to screen"),
    ("A destra", "On the right"),
    ("A sinistra", "On the left"),
    ("Del gioco", "The game's"),
    ("Di Windows", "Windows'"),
    ("Originali", "Original"),
    ("Contorno", "Outline"),
    ("Fondo scuro", "Dark band"),
    ("Leggera", "Faint"),
    ("Media", "Medium"),
    ("Marcata", "Strong"),
    ("Regolari", "Even"),
    ("Levigati", "Smoothed"),
    ("Sincronizzazione verticale", "Vertical sync"),
    ("nessuno", "none"),
    ("Sì", "Yes"),
    (
        "Immagini in alta definizione al posto di quelle originali, dalla cartella hd-packs. Vale dalla prossima partita caricata.",
        "High-definition pictures in place of the original ones, from the hd-packs folder. Takes effect from the next game loaded.",
    ),
    (
        "Anche il terreno del pacchetto HD, se ne ha uno.",
        "The HD pack's terrain too, if it has one.",
    ),
    // Their buttons and lines.
    ("Predefiniti", "Defaults"),
    ("Annulla", "Cancel"),
    (
        "Scrivi il numero e premi Invio; 0 toglie il limite, Esc annulla.",
        "Type the number and press Enter; 0 removes the limit, Esc cancels.",
    ),
    ("Premi un tasto…", "Press a key…"),
    (
        "Premi il nuovo tasto; Esc annulla.",
        "Press the new key; Esc cancels.",
    ),
    (
        "Aggiunta di questa versione, assente nell'originale.",
        "An addition of this version, not in the original.",
    ),
    // What each setting does.
    (
        "Volumi, voci e suoni del gioco.",
        "Volumes, voices and sounds of the game.",
    ),
    (
        "La partita, lo scorrimento della mappa, il tuo nome e la lingua.",
        "The game, the scrolling of the map, your name and the language.",
    ),
    (
        "La finestra del gioco e l'aspetto dell'interfaccia.",
        "The game's window and the look of the interface.",
    ),
    (
        "Gli effetti grafici moderni, tutti facoltativi e spenti all'inizio.",
        "The modern graphics effects, all optional and off at first.",
    ),
    (
        "I tasti dei comandi sulla mappa.",
        "The keys of the map commands.",
    ),
    (
        "Effetti, voci e rumori della mappa: l'interruttore li spegne, il cursore ne regola il volume.",
        "Effects, voices and noises of the map: the switch turns them off, the slider sets their volume.",
    ),
    (
        "La musica di menu e missioni: l'interruttore la spegne, il cursore ne regola il volume.",
        "The music of menus and missions: the switch turns it off, the slider sets its volume.",
    ),
    (
        "Le risposte delle unità quando le selezioni e dai loro ordini.",
        "The units' replies when you select them and give them orders.",
    ),
    (
        "Il suono degli edifici quando li selezioni.",
        "The sound of buildings when you select them.",
    ),
    (
        "Animali, vento e pioggia intorno alla parte di mappa che guardi.",
        "Animals, wind and rain around the part of the map you are looking at.",
    ),
    (
        "Quanto scorre veloce la partita aperta; si regola solo durante una partita.",
        "How fast the open game runs; it is set only during a game.",
    ),
    (
        "Pioggia e neve sulla mappa, con il loro effetto sulle unità.",
        "Rain and snow on the map, with their effect on the units.",
    ),
    (
        "Il passare del giorno e della notte, che cambia luce e visibilità.",
        "The passing of day and night, which changes light and sight.",
    ),
    (
        "Il pannello dei trucchi di questa partita (tasto F7).",
        "The cheat panel of this game (F7 key).",
    ),
    (
        "Quanto velocemente si sposta la mappa con frecce e bordi dello schermo.",
        "How fast the map moves with the arrows and the screen's edges.",
    ),
    (
        "La mappa si sposta quando porti il puntatore ai bordi dello schermo.",
        "The map moves when you bring the pointer to the screen's edges.",
    ),
    (
        "Il nome mostrato sulle tue unità.",
        "The name shown over your units.",
    ),
    (
        "Apri l'elenco e scegli la lingua di testi e voci.",
        "Open the list and choose the language of texts and voices.",
    ),
    (
        "Le missioni delle campagne già raggiunte restano da scegliere; l'originale mostra solo la prima.",
        "The campaign missions already reached stay to choose from; the original lists only the first.",
    ),
    (
        "Il gioco occupa tutto lo schermo, senza bordi; altrimenti è in una finestra (anche Alt+Invio).",
        "The game fills the whole screen, borderless; otherwise it is in a window (Alt+Enter too).",
    ),
    (
        "Trascina i bordi della finestra per cambiarne le dimensioni, che restano per la prossima volta; qui ne scegli una pronta.",
        "Drag the window's edges to resize it, and the size stays for next time; here you pick a ready-made one.",
    ),
    (
        "I fotogrammi seguono la frequenza dello schermo, senza strappi nell'immagine; il limite dei fotogrammi allora non serve e si spegne.",
        "The frames follow the display's refresh rate, without tearing; the frame limit is then of no use and switches off.",
    ),
    (
        "I fotogrammi al secondo massimi: trascina la barra o scrivi il numero; in fondo alla barra nessun limite. Spento con la sincronizzazione verticale.",
        "The most frames per second: drag the bar or type the number; at the bar's end there is no limit. Off with vertical sync.",
    ),
    (
        "Pixel nitidi: l'interfaccia ingrandita di un numero intero di volte. Adatta: riempie lo schermo.",
        "Sharp pixels: the interface enlarged a whole number of times. Fit: it fills the screen.",
    ),
    (
        "Da che parte dello schermo sta il pannello dei comandi durante la partita.",
        "Which side of the screen holds the command panel during a game.",
    ),
    (
        "Il puntatore disegnato dal gioco o quello di Windows, con lo stesso disegno.",
        "The pointer drawn by the game or Windows' own, with the same picture.",
    ),
    (
        "Come si leggono messaggi e consigli sulla mappa: con l'ombra originale, un contorno nero o un fondo scuro.",
        "How messages and hints read on the map: with the original shadow, a black outline or a dark band.",
    ),
    (
        "Una griglia con le caselle libere e occupate mentre piazzi un edificio, e quanto si vede.",
        "A grid of the free and blocked cells while you place a building, and how strong it is.",
    ),
    (
        "Sfumature lisce di notte, nelle ombre e nella nebbia, senza i 5 bit per colore dell'originale.",
        "Smooth shades at night, in shadows and fog, without the original's 5 bits per color.",
    ),
    (
        "Pixel originali, regolari a ogni zoom o levigati, con i bordi smussati.",
        "Original pixels, even at every zoom, or smoothed with softened edges.",
    ),
    (
        "Righe e curvatura di un vecchio monitor.",
        "Scan lines and curve of an old monitor.",
    ),
    (
        "Testi dell'interfaccia nitidi alla risoluzione dello schermo.",
        "Sharp interface texts at the screen's resolution.",
    ),
    (
        "Di notte fuochi, edifici e magie fanno luce intorno.",
        "At night fires, buildings and magic light up their surroundings.",
    ),
    (
        "Un alone luminoso intorno a fuochi, magie e fulmini.",
        "A bright glow around fire, magic and lightning.",
    ),
    (
        "Bordi sfumati della nebbia invece dei riquadri.",
        "Soft fog edges instead of squares.",
    ),
    (
        "Alberi che ondeggiano al vento e acqua che luccica.",
        "Trees swaying in the wind and glinting water.",
    ),
    (
        "La rotella ingrandisce scorrendo, con più passi.",
        "The wheel zooms smoothly, in more steps.",
    ),
    (
        "Fai clic e premi il nuovo tasto del comando; Esc annulla.",
        "Click, then press the command's new key; Esc cancels.",
    ),
    (
        "Rimette le impostazioni di questa scheda come all'inizio; nome, lingua e dimensioni della finestra restano.",
        "Puts the settings of this tab back as they first were; name, language and window size stay.",
    ),
    (
        "Chiude rimettendo tutto com'era all'apertura delle opzioni (anche Esc).",
        "Closes putting everything back as it was when the settings opened (Esc too).",
    ),
    // Other controls this version adds.
    ("Scorrimento", "Scroll"),
    ("Resa dell'IA", "AI surrender"),
    (
        "RESA DELL'IA: con la BANDIERA bianca i regni del computer si arrendono quando perdono, con le SPADE combattono fino alla fine",
        "AI SURRENDER: with the white FLAG the computer's kingdoms surrender when they are losing, with the SWORDS they fight to the end",
    ),
    // The commands of the keys page.
    ("Scorri a sinistra", "Scroll left"),
    ("Scorri a destra", "Scroll right"),
    ("Scorri in alto", "Scroll up"),
    ("Scorri in basso", "Scroll down"),
    ("Centra la selezione", "Center the selection"),
    ("Unità successiva del gruppo", "Next unit of the group"),
    ("Ultimo evento", "Latest event"),
    ("Evento precedente", "Previous event"),
    ("Evento successivo", "Next event"),
    ("Destinazione o raduno", "Destination or rally point"),
    ("Barre della salute", "Health bars"),
    ("Alberi trasparenti", "Transparent trees"),
    ("Elimina la selezione", "Delete the selection"),
    ("Aumenta la velocità", "Increase the speed"),
    ("Riduci la velocità", "Decrease the speed"),
    ("Salvataggio rapido", "Quick save"),
    ("Caricamento rapido", "Quick load"),
    ("Punteggio e tempo", "Score and time"),
    (
        "Pagina precedente dell'inventario",
        "Previous inventory page",
    ),
    ("Pagina seguente dell'inventario", "Next inventory page"),
    ("Aiuto", "Help"),
    ("Diplomazia", "Diplomacy"),
    ("Obiettivi", "Objectives"),
    ("Opzioni", "Options"),
    ("Menu della partita", "Game menu"),
    ("Conversazione", "Chat"),
    ("Tributi", "Tribute"),
    ("Pannello dei trucchi", "Cheat panel"),
    // Key names.
    ("Spazio", "Space"),
    ("Freccia sinistra", "Left arrow"),
    ("Freccia destra", "Right arrow"),
    ("Freccia su", "Up arrow"),
    ("Freccia giù", "Down arrow"),
    ("Invio", "Enter"),
    ("Canc", "Delete"),
    ("Ins", "Insert"),
    ("Fine", "End"),
    ("Pag su", "Page Up"),
    ("Pag giù", "Page Down"),
    ("Tasto Indietro", "Backspace"),
    ("+ (tastierino)", "+ (keypad)"),
    ("- (tastierino)", "- (keypad)"),
    ("* (tastierino)", "* (keypad)"),
    ("/ (tastierino)", "/ (keypad)"),
    ("Invio (tastierino)", "Enter (keypad)"),
    ("{} (tastierino)", "{} (keypad)"),
    // The menus' notices.
    ("Inizializzazione dell'audio…", "Starting the audio…"),
    ("Audio non disponibile", "Audio not available"),
    (
        "Impostazioni non leggibili ({}): ripristinati i valori predefiniti.",
        "Settings could not be read ({}): the defaults are restored.",
    ),
    (
        "La modalità multigiocatore non è disponibile in questa versione.",
        "Multiplayer is not available in this version.",
    ),
    ("Eroe", "Hero"),
    ("Nessuna missione selezionata", "No mission selected"),
    ("(missione non installata)", "(mission not installed)"),
    (
        "La missione del salvataggio non è presente",
        "The saved game's mission is not installed",
    ),
    ("Missione non trovata", "Mission not found"),
    ("Mappa casuale {}", "Random map {}"),
    ("{} · {}×{} · seme {}", "{} · {}×{} · seed {}"),
    ("Caricamento di «{}»…", "Loading “{}”…"),
    ("Ripristino di «{}»…", "Restoring “{}”…"),
    (
        "Un salvataggio è già in corso",
        "A save is already in progress",
    ),
    (
        "Attendi il completamento del salvataggio",
        "Wait for the save to finish",
    ),
    ("Nessuna mappa aperta", "No map is open"),
    ("Simulazione non inizializzata", "The game has not started"),
    ("Salvataggio interrotto", "Save interrupted"),
    ("Salvataggio non riuscito: {}", "Save failed: {}"),
    ("Mappa successiva non trovata: {}", "Next map not found: {}"),
    (
        "Impossibile riprodurre intro: {}",
        "Cannot play the intro: {}",
    ),
    // The random maps' types, named as the American release names them.
    ("Casuale", "Random"),
    ("Arcipelaghi", "Archipelagos"),
    ("Isole", "Island"),
    ("Continente", "Continental"),
    ("Laghi", "Lakes"),
    ("Terra", "Dry"),
    // The interface of the map.
    (
        "Annulla e restituisci il costo",
        "Cancel and refund the cost",
    ),
    ("Indietro", "Back"),
    (
        "Trucchi\nApre la finestra dei trucchi di questa partita",
        "Cheats\nOpens the cheat window of this game",
    ),
    ("Trucchi", "Cheats"),
    (
        "Apre la finestra dei trucchi di questa partita",
        "Opens the cheat window of this game",
    ),
    (
        "Usato un trucco, la partita resta segnata come partita con trucchi",
        "A cheat was used: the game stays marked as a game with cheats",
    ),
    ("Chiude la finestra dei trucchi", "Closes the cheat window"),
    // The cheat panel.
    ("TRUCCHI", "CHEATS"),
    ("CHIUDI", "CLOSE"),
    ("Partita", "Game"),
    (
        "Risorse, popolazione, costruzione, nebbia, mappa, ora del giorno, tecnologie e missione",
        "Resources, population, building, fog, map, time of day, technologies and mission",
    ),
    ("Oggetti", "Objects"),
    (
        "Trucchi da applicare a un'unità o a un edificio cliccandolo sulla mappa",
        "Cheats to apply to a unit or a building by clicking it on the map",
    ),
    ("Unità", "Units"),
    (
        "Crea un'unità di qualunque regno nel punto della mappa che scegli",
        "Creates a unit of any kingdom at the point of the map you choose",
    ),
    ("Edifici", "Buildings"),
    (
        "Crea un edificio già costruito di qualunque regno nel punto della mappa che scegli",
        "Creates a finished building of any kingdom at the point of the map you choose",
    ),
    (
        "Cambia a piacere i rapporti fra due regni",
        "Changes the relations between two kingdoms at will",
    ),
    ("Nessun regno", "No kingdom"),
    ("Regno {}", "Kingdom {}"),
    ("Regno", "Kingdom"),
    ("Europea", "European"),
    ("Araba", "Arabian"),
    ("Asiatica", "Asian"),
    ("europea", "European"),
    ("araba", "Arabian"),
    ("asiatica", "Asian"),
    ("Alleato", "Ally"),
    (
        "{a} considera {b} un alleato: non lo attacca",
        "{a} regards {b} as an ally: it does not attack it",
    ),
    ("Neutrale", "Neutral"),
    (
        "{a} considera {b} neutrale: non lo attacca",
        "{a} regards {b} as neutral: it does not attack it",
    ),
    ("Nemico", "Enemy"),
    (
        "{a} considera {b} un nemico e lo attacca",
        "{a} regards {b} as an enemy and attacks it",
    ),
    ("Condivide la vista", "Shares vision"),
    (
        "{b} vede ciò che vedono le unità di {a}",
        "{b} sees what the units of {a} see",
    ),
    ("Condivide le risorse", "Shares resources"),
    (
        "{b} può spendere le risorse di {a}",
        "{b} can spend the resources of {a}",
    ),
    ("Condivide le unità", "Shares units"),
    (
        "{b} può comandare le unità di {a}",
        "{b} can command the units of {a}",
    ),
    ("Vittoria condivisa", "Shared victory"),
    ("{a} vince insieme a {b}", "{a} wins together with {b}"),
    ("Vuole la guerra", "Wants war"),
    (
        "{a} vuole la guerra con {b}: basta che uno dei due la voglia e diventano nemici",
        "{a} wants war with {b}: if either of them wants it, they become enemies",
    ),
    ("Vuole la pace", "Wants peace"),
    (
        "{a} vuole la pace con {b}: quando la vogliono tutti e due diventano neutrali",
        "{a} wants peace with {b}: when both want it, they become neutral",
    ),
    ("Vuole l'alleanza", "Wants alliance"),
    (
        "{a} vuole l'alleanza con {b}: quando la vogliono tutti e due diventano alleati",
        "{a} wants an alliance with {b}: when both want it, they become allies",
    ),
    ("Costo", "Cost"),
    (
        " (In questa partita le risorse sono illimitate.)",
        " (Resources are unlimited in this game.)",
    ),
    ("Risorse", "Resources"),
    (
        "Aggiunge oro, pietra, cibo e legna al tuo regno",
        "Adds gold, stone, food and wood to your kingdom",
    ),
    (
        "Aggiunge 10 000 di oro, pietra, cibo e legna al tuo regno.",
        "Adds 10,000 gold, stone, food and wood to your kingdom.",
    ),
    (
        "Aggiunge 50 000 di oro, pietra, cibo e legna al tuo regno.",
        "Adds 50,000 gold, stone, food and wood to your kingdom.",
    ),
    ("Popolazione massima", "Population limit"),
    (
        "Il limite della popolazione del tuo regno",
        "Your kingdom's population limit",
    ),
    ("Porta a 1000", "Raise to 1000"),
    ("Già a 1000", "Already 1000"),
    (
        "Porta a 1000 il limite della popolazione del tuo regno, senza bisogno di case",
        "Raises your kingdom's population limit to 1000, with no need for houses",
    ),
    ("Costruzione immediata", "Instant building"),
    (
        "Cantieri, unità e ricerche si completano subito",
        "Construction sites, units and research are finished at once",
    ),
    (
        "Quando è attiva, ogni cantiere si completa al primo colpo di un contadino e le unità e le ricerche escono subito, per tutti i regni. Clicca per attivarla o spegnerla",
        "When on, every construction site is finished by a peasant's first blow and units and research come out at once, for every kingdom. Click to switch it on or off",
    ),
    ("Nessun requisito", "No requirements"),
    (
        "Costruire, creare e ricercare senza i requisiti",
        "Build, create and research without the requirements",
    ),
    (
        "Quando è attivo, si possono costruire edifici, creare unità e fare ricerche senza gli edifici e le tecnologie che servirebbero, per tutti i regni. Clicca per attivarlo o spegnerlo",
        "When on, buildings can be built, units created and research done without the buildings and technologies they would need, for every kingdom. Click to switch it on or off",
    ),
    ("Nebbia di guerra", "Fog of war"),
    (
        "La nebbia che nasconde ciò che le tue unità non vedono",
        "The fog that hides what your units cannot see",
    ),
    ("Togli", "Remove"),
    ("Già tolta", "Already removed"),
    (
        "Toglie la nebbia di guerra per il resto della partita: vedi tutto ciò che si muove sulla mappa",
        "Removes the fog of war for the rest of the game: you see everything that moves on the map",
    ),
    ("Mappa", "Map"),
    (
        "Le zone della mappa non ancora esplorate",
        "The areas of the map not yet explored",
    ),
    ("Rivela tutta", "Reveal all"),
    ("Già esplorata", "Already explored"),
    (
        "Rende esplorata tutta la mappa: vedi il terreno e gli edifici, ma le unità solo dove arriva la vista delle tue",
        "Explores the whole map: you see the ground and the buildings, but units only where your own units can see",
    ),
    ("Ora del giorno", "Time of day"),
    (
        "L'ora dell'orologio della partita, che decide la luce del giorno e della notte",
        "The hour of the game's clock, which sets the light of day and night",
    ),
    (
        "Un'ora indietro (con Maiusc dieci)",
        "One hour back (ten with Shift)",
    ),
    (
        "Un'ora avanti (con Maiusc dieci)",
        "One hour on (ten with Shift)",
    ),
    (
        "Cambia l'ora del giorno con le frecce",
        "Change the time of day with the arrows",
    ),
    ("Tecnologia", "Technology"),
    (
        "Una ricerca del tuo regno, completata senza aspettare né pagare",
        "A research of your kingdom, completed without waiting or paying",
    ),
    ("nessuna da scoprire", "none left to discover"),
    ("La tecnologia precedente", "The previous technology"),
    ("La tecnologia seguente", "The next technology"),
    ("Scopri", "Discover"),
    (
        "Completa subito per il tuo regno: {}",
        "Completes it at once for your kingdom: {}",
    ),
    ("Animali e mostri", "Animals and monsters"),
    (
        "Le unità della Natura: animali selvatici e mostri",
        "Nature's units: wild animals and monsters",
    ),
    ("Togli dalla mappa", "Remove from the map"),
    ("Nessuno sulla mappa", "None on the map"),
    (
        "Fa sparire dalla mappa tutte le unità della Natura: animali selvatici e mostri",
        "Removes all of Nature's units from the map: wild animals and monsters",
    ),
    ("Missione", "Mission"),
    (
        "La missione di questa campagna",
        "The mission of this campaign",
    ),
    ("Passa alla successiva", "Skip to the next"),
    ("Nessuna successiva", "No next mission"),
    ("Solo nelle campagne", "Campaigns only"),
    (
        "Lascia questa missione e apre subito la mappa successiva della campagna",
        "Leaves this mission and opens the campaign's next map at once",
    ),
    (
        "Scegli un trucco: la finestra si chiude e clicchi sulla mappa l'unità o l'edificio a cui applicarlo. Tieni premuto Maiusc per cliccarne altri, tasto destro per finire.",
        "Choose a cheat: the window closes and you click on the map the unit or building to apply it to. Hold Shift to click more, right-click to finish.",
    ),
    ("Invulnerabile", "Invulnerable"),
    (
        "Non subisce più danni. Un altro clic lo rende di nuovo vulnerabile.",
        "It takes no more damage. Another click makes it vulnerable again.",
    ),
    (
        "Rende invulnerabile l'oggetto che clicchi: non subisce più danni. Cliccarlo di nuovo lo rende di nuovo vulnerabile",
        "Makes the object you click invulnerable: it takes no more damage. Clicking it again makes it vulnerable again",
    ),
    ("Prendi il comando", "Take command"),
    (
        "Gli dai ordini anche se è di un altro regno. Un altro clic lo restituisce.",
        "You give it orders even if it belongs to another kingdom. Another click gives it back.",
    ),
    (
        "Puoi dare ordini all'oggetto che clicchi anche se è di un altro regno. Cliccarlo di nuovo lo restituisce",
        "You can give orders to the object you click even if it belongs to another kingdom. Clicking it again gives it back",
    ),
    ("Guarda con i suoi occhi", "See through its eyes"),
    (
        "Vedi ciò che vede, anche se è di un altro regno. Un altro clic smette.",
        "You see what it sees, even if it belongs to another kingdom. Another click stops.",
    ),
    (
        "Vedi ciò che vede l'oggetto che clicchi, anche se è di un altro regno. Cliccarlo di nuovo smette",
        "You see what the object you click sees, even if it belongs to another kingdom. Clicking it again stops",
    ),
    ("Dai al regno", "Give to kingdom"),
    (
        "L'oggetto che clicchi passa al regno scelto: {}",
        "The object you click goes to the chosen kingdom: {}",
    ),
    ("Il regno precedente", "The previous kingdom"),
    ("Il regno seguente", "The next kingdom"),
    (
        "Il regno a cui passa l'oggetto che clicchi",
        "The kingdom the object you click goes to",
    ),
    (
        "Crea le unità e gli edifici della civiltà {}",
        "Creates the units and buildings of the {} civilization",
    ),
    (
        "Il regno a cui va quello che crei",
        "The kingdom what you create goes to",
    ),
    (
        "Il regno di cui cambi i rapporti",
        "The kingdom whose relations you change",
    ),
    (
        "Il regno verso cui cambiano",
        "The kingdom they change toward",
    ),
    (
        "Come {} considera {}: clicca una casella per accenderla o spegnerla.",
        "How {} regards {}: click a box to switch it on or off.",
    ),
    (
        "Scegli due regni diversi.",
        "Choose two different kingdoms.",
    ),
    ("{}. Ora: {}", "{}. Now: {}"),
    ("sì", "yes"),
    ("un'unità", "a unit"),
    (
        "un edificio, che arriva già costruito",
        "a building, which arrives already built",
    ),
    (
        "Clicca {}, poi il punto della mappa dove metterlo. Tieni premuto Maiusc per metterne altri, tasto destro per finire.",
        "Click {}, then the point of the map where to put it. Hold Shift to put more, right-click to finish.",
    ),
    ("Partita con trucchi: {}", "Game with cheats: {}"),
    (
        "Maiusc per continuare, tasto destro per finire.",
        "Shift to go on, right-click to finish.",
    ),
    (
        "Clicca sulla mappa dove mettere: {}. {}",
        "Click on the map where to put: {}. {}",
    ),
    (
        "Clicca l'oggetto da rendere invulnerabile (o di nuovo vulnerabile).",
        "Click the object to make invulnerable (or vulnerable again).",
    ),
    (
        "Clicca l'oggetto di cui prendere il comando (o da restituire).",
        "Click the object to take command of (or to give back).",
    ),
    (
        "Clicca l'oggetto con cui guardare (o con cui smettere).",
        "Click the object to see through (or to stop).",
    ),
    (
        "Clicca l'oggetto da dare al regno scelto.",
        "Click the object to give to the chosen kingdom.",
    ),
    // Saved games.
    (
        "Versione della sessione non supportata",
        "Session version not supported",
    ),
    ("Archivio della mappa non valido", "Invalid map archive"),
    (
        "Dimensioni o stato della sessione non validi",
        "Invalid session size or state",
    ),
    (
        "Riferimenti dell'inventario non validi",
        "Invalid inventory references",
    ),
    (
        "Contenuto dell'inventario non valido",
        "Invalid inventory contents",
    ),
    (
        "Collegamento dell'inventario non valido",
        "Invalid inventory link",
    ),
    ("Ciclo nell'inventario", "Loop in an inventory"),
    (
        "Riferimenti della mappa o dell'interfaccia non validi",
        "Invalid map or interface references",
    ),
    ("Ritratto salvato non valido", "Invalid saved portrait"),
    ("Salvataggio non valido", "Invalid saved game"),
    ("Salvataggio non riconosciuto", "Saved game not recognized"),
    (
        "Versione del salvataggio non supportata",
        "Saved game version not supported",
    ),
    (
        "Salvataggio troppo grande o danneggiato",
        "Saved game too large or damaged",
    ),
    (
        "Metadati del salvataggio non validi",
        "Invalid saved game details",
    ),
    ("Salvataggio troncato", "Saved game cut short"),
    (
        "Lunghezza del salvataggio non valida",
        "Invalid saved game length",
    ),
    (
        "Controllo d'integrità del salvataggio fallito",
        "Saved game failed its integrity check",
    ),
    (
        "Sessione compressa danneggiata",
        "Compressed session damaged",
    ),
    (
        "Salvataggio di una versione precedente di ReTzar: non si può più riprendere",
        "Saved by an earlier version of ReTzar: it can no longer be resumed",
    ),
    ("Salvataggio troppo grande", "Saved game too large"),
    (
        "Percorso del salvataggio non valido",
        "Invalid saved game path",
    ),
    (
        "Dato della mappa non riconosciuto",
        "Map data not recognized",
    ),
    ("Dato della mappa troppo grande", "Map data too large"),
    ("Dato della mappa danneggiato", "Map data damaged"),
    (
        "Archivio della mappa troppo grande",
        "Map archive too large",
    ),
    (
        "Salvataggio con dati della mappa non risolti",
        "Saved game with unresolved map data",
    ),
    // Starting a map, and the errors that stop the program.
    (
        "Regno {}: nessuna posizione iniziale nella mappa",
        "Kingdom {}: no starting position on the map",
    ),
    (
        "Regno {}: spazio insufficiente per il castello",
        "Kingdom {}: not enough room for the castle",
    ),
    (
        "Regno {}: spazio insufficiente per i contadini",
        "Kingdom {}: not enough room for the peasants",
    ),
    (
        "Identificatori degli oggetti esauriti",
        "No object identifiers left",
    ),
    (
        "Nessun archivio del gioco trovato",
        "No archive of the game found",
    ),
    (
        "Installazione di Tzar non trovata vicino a {}. Usa --source CARTELLA.",
        "Tzar installation not found near {}. Use --source FOLDER.",
    ),
    (
        "ReTzar non può continuare:\n\n{}",
        "ReTzar cannot continue:\n\n{}",
    ),
    (
        "ReTzar si è chiuso per un errore interno.\n\n{}\n\nDettagli in crash.log.",
        "ReTzar closed because of an internal error.\n\n{}\n\nDetails in crash.log.",
    ),
    (
        "Recuperata la precedente copia valida del salvataggio.",
        "The previous valid copy of the save was recovered.",
    ),
    (
        "Salvataggio precedente: ripristinata la vista iniziale, senza stato della simulazione.",
        "Older save: the starting view was restored, without the state of the simulation.",
    ),
    (
        "Nessuna scheda video Vulkan trovata. ReTzar disegna solo con Vulkan: aggiorna i driver della scheda video.",
        "No Vulkan graphics card found. ReTzar draws only with Vulkan: update the graphics card's drivers.",
    ),
    (
        "Nessuna scheda video Metal trovata. ReTzar richiede una scheda video compatibile con Metal su macOS.",
        "No Metal graphics card found. ReTzar requires a Metal-compatible graphics card on macOS.",
    ),
    // The portable copy's original copy (`original.rs`).
    (
        "Benvenuto in ReTzar! Scegli la cartella della tua copia di Tzar (GOG, Steam o CD). ReTzar leggerà i suoi file e ricorderà la cartella per i prossimi avvii.",
        "Welcome to ReTzar! Choose the folder containing your copy of Tzar (GOG, Steam or CD). ReTzar will read its files and remember the folder for future launches.",
    ),
    (
        "Scegli la cartella in cui è installato Tzar",
        "Choose the folder where Tzar is installed",
    ),
    (
        "Per giocare con ReTzar serve una copia originale di Tzar (dal CD, da GOG o da Steam): alla prossima partenza scegli la cartella in cui è installata.",
        "To play ReTzar you need an original copy of Tzar (from the CD, GOG or Steam): at the next start, choose the folder where it is installed.",
    ),
    (
        "In {} non c'è una copia originale di Tzar.\n\nScegli la cartella in cui è installato il gioco.",
        "There is no original copy of Tzar in {}.\n\nChoose the folder where the game is installed.",
    ),
    // The first start of the portable copy (`first_start.rs`).
    (
        "Benvenuto in ReTzar! Il gioco usa la tua copia di Tzar (GOG, Steam o CD): scegli la cartella in cui è installato e ReTzar ne ricaverà i suoi dati. Serve solo la prima volta.",
        "Welcome to ReTzar! The game uses your own copy of Tzar (GOG, Steam or CD): choose the folder where it is installed and ReTzar will make its data from it. This is needed only the first time.",
    ),
    (
        "ReTzar non può scrivere nella sua cartella ({}): spostalo in una cartella tua, per esempio sul Desktop o in Documenti.",
        "ReTzar cannot write in its folder ({}): move it to a folder of yours, for example on the Desktop or in Documents.",
    ),
    (
        "ReTzar sta creando i dati del gioco dalla tua copia di Tzar…",
        "ReTzar is making the game's data from your copy of Tzar…",
    ),
    ("Controllo dei dati…", "Checking the data…"),
    (
        "Non è stato possibile creare i dati del gioco: {}",
        "The game's data could not be made: {}",
    ),
    // Network games (`net.rs`, `menu/network.rs`, `frontend/net.rs`).
    (
        "Scegli una partita dell'elenco",
        "Choose a game from the list",
    ),
    ("Mappa casuale {}×{}", "Random map {}×{}"),
    ("{} regni", "{} kingdoms"),
    ("SERVER ATTIVO", "SERVER RUNNING"),
    ("SERVER IN QUESTO PC", "SERVER ON THIS PC"),
    ("in corso", "playing"),
    ("privata", "private"),
    ("aperta", "open"),
    (
        "Server (indirizzo IP o nome)",
        "Server (IP address or name)",
    ),
    (
        "Password (vuota: stanza aperta)",
        "Password (empty: open room)",
    ),
    (
        "Server in questo PC: porta {}",
        "Server on this PC: port {}",
    ),
    ("Nessuna partita: creane una", "No games: create one"),
    (
        "Scrivi il server e premi CERCA",
        "Enter the server and press SEARCH",
    ),
    ("Ospite: {}", "Host: {}"),
    ("Giocatori: {}", "Players: {}"),
    ("Con password", "With password"),
    ("Senza password", "Without password"),
    (
        "Scrivi l'indirizzo del server",
        "Enter the server's address",
    ),
    ("Connessione a {}…", "Connecting to {}…"),
    (
        "Impossibile collegarsi a {}: {}",
        "Cannot connect to {}: {}",
    ),
    ("Partita di {}", "{}'s game"),
    ("Server di questo PC fermato", "Server on this PC stopped"),
    (
        "Server avviato: gli altri scrivono l'IP di questo PC (anche di Hamachi o Radmin VPN)",
        "Server started: the others enter this PC's IP (Hamachi or Radmin VPN ones too)",
    ),
    (
        "Impossibile avviare il server: {}",
        "Cannot start the server: {}",
    ),
    (
        "La mappa ha {} regni per {} giocatori: scegline un'altra",
        "The map has {} kingdoms for {} players: choose another",
    ),
    ("Connesso al server", "Connected to the server"),
    ("{} è entrato nella stanza", "{} joined the room"),
    ("{} ha lasciato la partita", "{} left the game"),
    ("Connessione persa: {}", "Connection lost: {}"),
    (
        "Partita non valida: avete la stessa versione del gioco?",
        "Invalid game: do you all have the same version of the game?",
    ),
    (
        "Versione del gioco diversa da quella del server: aggiorna il gioco o il server.",
        "The game's version differs from the server's: update the game or the server.",
    ),
    (
        "Il server ha troppe stanze aperte",
        "The server has too many open rooms",
    ),
    ("La stanza non esiste più", "The room no longer exists"),
    (
        "La partita di questa stanza è già cominciata",
        "This room's game has already started",
    ),
    ("La stanza è piena", "The room is full"),
    ("Password sbagliata", "Wrong password"),
    (
        "L'ospite ha un'altra versione del gioco: dovete avere la stessa.",
        "The host has another version of the game: you must have the same one.",
    ),
    ("Il server è pieno", "The server is full"),
    (
        "Connessione chiusa dal server",
        "The server closed the connection",
    ),
    ("Indirizzo non trovato", "Address not found"),
    (
        "Ti manca la mappa «{}»: mettila nella cartella Maps accanto a ReTzar",
        "You are missing the map «{}»: put it in the Maps folder next to ReTzar",
    ),
    // The map editor (`editor.rs`, `frontend/editor.rs`, the cheat panel's editor pages).
    ("+ Nuova mappa…", "+ New map…"),
    (
        "Alberi, oro, pietra e animali",
        "Trees, gold, stone and animals",
    ),
    ("Cambia nome", "Rename"),
    ("Cancella oggetti", "Erase objects"),
    ("Caselle per lato", "Tiles per side"),
    (
        "Clicca un terreno, poi dipingilo sulla mappa tenendo premuto il tasto sinistro. Tasto destro per finire.",
        "Click a terrain, then paint it on the map holding the left button. Right button to finish.",
    ),
    (
        "Clicca {}, poi i punti della mappa dove metterlo. Tasto destro per finire.",
        "Click {}, then the spots on the map where to put it. Right button to finish.",
    ),
    (
        "Copre tutta la mappa di un solo terreno e toglie alberi e oggetti",
        "Covers the whole map with one terrain and removes trees and objects",
    ),
    ("Dimensione", "Size"),
    (
        "Dipingi il terreno della mappa: acqua, prato, deserto, rocce…",
        "Paint the map's terrain: water, grass, desert, rocks…",
    ),
    ("Dipingi «{}» sulla mappa", "Paint «{}» on the map"),
    ("EDITOR DI MAPPE", "MAP EDITOR"),
    (
        "Editor\nApre la finestra dell'editor di mappe (F7)",
        "Editor\nOpens the map editor window (F7)",
    ),
    ("Fatto", "Done"),
    (
        "I regni che giocano su questa mappa",
        "The kingdoms that play on this map",
    ),
    ("Il nome della mappa", "The map's name"),
    (
        "Il nome della mappa e il salvataggio",
        "The map's name and saving",
    ),
    (
        "Il nome della mappa nell'elenco delle mappe",
        "The map's name in the list of maps",
    ),
    (
        "Il regno a cui vanno gli animali da allevare",
        "The kingdom the farm animals belong to",
    ),
    (
        "La mappa non è ancora salvata. Per uscire dall'editor: Esc, poi Esci.",
        "The map is not saved yet. To leave the editor: Esc, then Quit.",
    ),
    ("MODIFICA", "EDIT"),
    (
        "Metti un edificio già costruito di qualunque regno nel punto della mappa che scegli",
        "Put a finished building of any kingdom on the spot of the map you choose",
    ),
    (
        "Metti un'unità di qualunque regno nel punto della mappa che scegli",
        "Put a unit of any kingdom on the spot of the map you choose",
    ),
    ("Natura", "Nature"),
    ("Nome", "Name"),
    ("Pennello", "Brush"),
    ("Pennello più grande", "Bigger brush"),
    ("Pennello più piccolo", "Smaller brush"),
    ("Pianta alberi", "Plant trees"),
    (
        "Pianta alberi dove passi col tasto sinistro",
        "Plants trees where you pass with the left button",
    ),
    (
        "Quante caselle tocca il pennello",
        "How many tiles the brush covers",
    ),
    ("Regni", "Kingdoms"),
    ("Salva la mappa", "Save the map"),
    (
        "Salva la mappa nella cartella Maps: apparirà fra le mappe personalizzate e nelle partite in rete",
        "Saves the map in the Maps folder: it will show among the custom maps and in network games",
    ),
    (
        "Salvata in {}. Per uscire dall'editor: Esc, poi Esci.",
        "Saved in {}. To leave the editor: Esc, then Quit.",
    ),
    (
        "Scrivi il nome della mappa; Invio per finire",
        "Type the map's name; Enter to finish",
    ),
    ("Svuota la mappa", "Clear the map"),
    ("Terreno", "Terrain"),
    ("Togli alberi", "Remove trees"),
    (
        "Toglie dalla mappa gli oggetti che clicchi: unità, edifici, oro, pietra… (anche il tasto Canc toglie quelli selezionati)",
        "Removes from the map the objects you click: units, buildings, gold, stone… (the Delete key also removes the selected ones)",
    ),
    (
        "Toglie gli alberi dove passi col tasto sinistro",
        "Removes trees where you pass with the left button",
    ),
    (
        "{}: clicca, poi il punto della mappa dove metterlo",
        "{}: click, then the spot of the map where to put it",
    ),
    ("Nuova mappa", "New map"),
    ("Tasto destro per finire.", "Right button to finish."),
    (
        "Dipingi «{}» tenendo premuto il tasto sinistro.",
        "Paint «{}» holding the left button.",
    ),
    (
        "Pianta alberi tenendo premuto il tasto sinistro.",
        "Plant trees holding the left button.",
    ),
    (
        "Togli alberi tenendo premuto il tasto sinistro.",
        "Remove trees holding the left button.",
    ),
    (
        "Clicca gli oggetti da togliere dalla mappa.",
        "Click the objects to remove from the map.",
    ),
    (
        "Clicca i punti della mappa dove metterlo.",
        "Click the spots on the map where to put it.",
    ),
    ("Qui non c'è posto.", "There is no room here."),
    ("Mappa salvata: {}", "Map saved: {}"),
    // The map editor's bar and rules window (`hud/editor_bar.rs`,
    // `hud/rules_panel.rs`, `script/edit.rs`).
    (
        "Terreni da dipingere e alberi",
        "Terrains to paint, and trees",
    ),
    (
        "Edifici già costruiti del regno scelto",
        "Finished buildings of the chosen kingdom",
    ),
    ("Unità del regno scelto", "Units of the chosen kingdom"),
    (
        "Oro, pietra, animali e pesci",
        "Gold, stone, animals and fish",
    ),
    ("Seleziona", "Select"),
    (
        "Seleziona gli oggetti della mappa. Maiusc e trascina un oggetto per copiarlo; R lo gira",
        "Select objects on the map. Shift and drag an object to copy it; R turns it",
    ),
    ("Cancella", "Delete"),
    ("Regno: {}", "Kingdom: {}"),
    (
        "Il regno a cui va quello che metti sulla mappa",
        "The kingdom that gets what you put on the map",
    ),
    ("Regole", "Rules"),
    (
        "Regole, eventi e azioni della mappa",
        "The map's rules, events and actions",
    ),
    ("Posizione ({}, {})", "Position ({}, {})"),
    (
        "Zona: da ({}, {}) a ({}, {})",
        "Area: from ({}, {}) to ({}, {})",
    ),
    (
        "Trascina sulla mappa la zona col tasto sinistro (destro: annulla)",
        "Drag the area on the map with the left button (right: cancel)",
    ),
    ("Eventi", "Events"),
    (
        "Gli eventi: ciò che accade nella partita",
        "Events: what happens in the game",
    ),
    ("Azioni", "Actions"),
    (
        "Le azioni che le regole eseguono",
        "The actions the rules carry out",
    ),
    ("Nuovo", "New"),
    ("Una nuova azione", "A new action"),
    ("Un nuovo evento", "A new event"),
    (
        "Cancella quello scelto, anche dalle regole che lo usano",
        "Deletes the chosen one, also from the rules that use it",
    ),
    (
        "Il nome dell'azione: lettere, numeri, spazi, _ e '",
        "The action's name: letters, digits, spaces, _ and '",
    ),
    (
        "Il nome dell'evento, che le condizioni usano: lettere, numeri e _",
        "The event's name, which conditions use: letters, digits and _",
    ),
    ("Tipo", "Type"),
    ("Il tipo precedente", "Previous type"),
    (
        "Il tipo: cambiandolo, i campi tornano ai valori di partenza",
        "The type: changing it resets the fields",
    ),
    ("Il tipo seguente", "Next type"),
    ("Nuova", "New"),
    ("Una nuova regola", "A new rule"),
    ("Cancella la regola scelta", "Deletes the chosen rule"),
    ("Il nome della regola", "The rule's name"),
    ("Condizione", "Condition"),
    (
        "Quando è vera (diversa da 0) la regola esegue le sue azioni. Esempio: Evento1 && $oro > 100",
        "When it is true (not 0) the rule carries out its actions. Example: Evento1 && $oro > 100",
    ),
    ("+ Evento", "+ Event"),
    (
        "Aggiunge alla condizione il nome dell'evento scelto sopra",
        "Adds the event chosen above to the condition",
    ),
    ("Azioni della regola", "The rule's actions"),
    ("Aggiungi", "Add"),
    (
        "Aggiunge alla regola l'azione scelta sopra",
        "Adds the action chosen above to the rule",
    ),
    (
        "Toglie dalla regola l'azione scelta (l'azione resta)",
        "Takes the chosen action out of the rule (the action stays)",
    ),
    ("Su", "Up"),
    (
        "Esegue prima l'azione scelta",
        "Runs the chosen action earlier",
    ),
    ("Giù", "Down"),
    (
        "Esegue dopo l'azione scelta",
        "Runs the chosen action later",
    ),
    (
        "Clicca e scrivi; Invio per finire",
        "Click and type; Enter to finish",
    ),
    ("La classe precedente", "Previous class"),
    ("La classe seguente", "Next class"),
    ("Dalla mappa", "From the map"),
    (
        "La classe dell'oggetto selezionato sulla mappa (chiudi questa finestra e selezionalo prima)",
        "The class of the object selected on the map (close this window and select it first)",
    ),
    ("Questi oggetti", "These objects"),
    ("Oggetti scelti sulla mappa", "Objects chosen on the map"),
    ("Per tipo", "By type"),
    (
        "Gli oggetti di una classe e di certi regni",
        "The objects of a class and of some kingdoms",
    ),
    ("Almeno quanti", "At least how many"),
    ("Al massimo quanti", "At most how many"),
    (
        "Quanti: un numero o un'espressione",
        "How many: a number or an expression",
    ),
    ("{} oggetti", "{} objects"),
    ("Aggiungi selezionati", "Add selected"),
    (
        "Aggiunge gli oggetti selezionati sulla mappa (chiudi questa finestra e selezionali prima)",
        "Adds the objects selected on the map (close this window and select them first)",
    ),
    ("Svuota", "Clear"),
    (
        "Toglie tutti gli oggetti dalla lista",
        "Takes every object out of the list",
    ),
    ("Tutti (non basta uno)", "All (one is not enough)"),
    (
        "Vale quando tutti gli oggetti lo fanno, non uno qualunque",
        "True when every object does it, not just any one",
    ),
    ("Rettangolo", "Rectangle"),
    ("Un rettangolo di caselle", "A rectangle of cells"),
    ("Intorno a un oggetto", "Around an object"),
    (
        "Le caselle intorno a un oggetto, dove sarà in quel momento",
        "The cells around an object, wherever it is at that moment",
    ),
    ("Oggetto {}", "Object {}"),
    (
        "L'oggetto selezionato sulla mappa (chiudi questa finestra e selezionalo prima)",
        "The object selected on the map (close this window and select it first)",
    ),
    (
        "Il raggio in caselle intorno all'oggetto",
        "The radius in cells around the object",
    ),
    ("Segna sulla mappa", "Mark on the map"),
    (
        "La finestra si chiude: trascina sulla mappa il rettangolo col tasto sinistro",
        "The window closes: drag the rectangle on the map with the left button",
    ),
    ("Un oggetto", "One object"),
    ("REGOLE", "RULES"),
    ("L'oggetto esiste", "Object exists"),
    ("Oggetto distrutto", "Object destroyed"),
    ("Oggetto entrato", "Object entered"),
    ("Oggetto uscito", "Object left"),
    ("Oggetto nella zona", "Object in area"),
    ("Il giocatore è stato sconfitto", "Player was defeated"),
    ("Il giocatore ha vinto", "Player has won"),
    ("Espressione dell'oggetto", "Object expression"),
    ("Aggiungi missione", "Add quest"),
    ("Togli missione", "Remove quest"),
    ("Cambia diplomazia", "Change diplomacy"),
    ("Cambia padrone dell'oggetto", "Change object owner"),
    ("Imposta proprietà dell'oggetto", "Set object property"),
    ("Espressione", "Expression"),
    ("Avvia tempo", "Start timer"),
    ("Ferma tempo", "Stop timer"),
    ("Il giocatore è sconfitto", "Player is defeated"),
    ("Il giocatore vince", "Player wins"),
    ("Mantieni la regola", "Keep the rule"),
    ("Carica mappa", "Load map"),
    ("Blocca la visuale", "Lock view"),
    ("Invia messaggio", "Send message"),
    ("Mostra la storia", "Show story"),
    ("Mostra messaggio", "Show message"),
    ("Genera oggetto", "Create object"),
    ("Sblocca la visuale", "Unlock view"),
    ("Ordine all'oggetto", "Order object"),
    ("Sposta la visuale", "Scroll view"),
    ("Avvia conversazione", "Start conversation"),
    ("Distruggi oggetto", "Destroy object"),
    ("Esplora zona", "Explore area"),
    ("Fai apparire l'oggetto", "Make object appear"),
    ("Cambia stato del giocatore", "Change player status"),
    ("Blocca o sblocca unità", "Lock or unlock units"),
    ("Cancella oggetto", "Remove object"),
    ("Attesa", "Wait"),
    ("Predefinito", "Default"),
    ("Muovi", "Move"),
    ("Attacca", "Attack"),
    ("Cattura", "Capture"),
    ("Scarica", "Unload"),
    ("Raccogli", "Gather"),
    ("Pattuglia", "Patrol"),
    ("Avanza", "Advance"),
    ("Fai la guardia", "Guard"),
    ("Qualunque oggetto", "Any object"),
    ("Qualunque unità", "Any unit"),
    ("Qualunque unità militare", "Any military unit"),
    ("Qualunque edificio", "Any building"),
    ("Qualunque oggetto importante", "Any major object"),
    ("Contenitore", "Container"),
    ("Zona", "Area"),
    ("Testo", "Text"),
    ("Immagine", "Picture"),
    ("Azione della missione", "Quest action"),
    ("Verso il regno", "Towards kingdom"),
    ("Rapporto", "Relation"),
    ("Nuovo padrone", "New owner"),
    ("Valore iniziale", "Starting value"),
    ("Conto alla rovescia", "Countdown"),
    ("Azione del tempo", "Timer action"),
    ("Durata (ms)", "Duration (ms)"),
    ("Suono", "Sound"),
    ("Chiudi alla fine", "Close at the end"),
    ("Titolo", "Title"),
    ("Classe", "Class"),
    ("Quantità", "Amount"),
    ("Civiltà", "Civilization"),
    ("Ordine", "Order"),
    ("Da", "From"),
    ("Non può vincere", "Cannot win"),
    ("Non può perdere", "Cannot lose"),
    ("Sblocca", "Unlock"),
    ("Millisecondi", "Milliseconds"),
    ("Azione", "Action"),
    ("Evento", "Event"),
    ("Regola", "Rule"),
    // The map editor's object properties and list of kinds.
    (
        "Clicca e scrivi un numero; Invio per finire",
        "Click and type a number; Enter to finish",
    ),
    (
        "Nascosto finché una regola non lo fa apparire",
        "Hidden until a rule makes it appear",
    ),
    (
        "Nella partita l'oggetto non c'è finché l'azione «Fai apparire l'oggetto» non lo mostra",
        "In the game the object is not there until the action «Make object appear» shows it",
    ),
    ("PROPRIETÀ DELL'OGGETTO", "OBJECT PROPERTIES"),
    ("Sottotitolo", "Subtitle"),
    ("Salute", "Health"),
    ("Salute massima", "Maximum health"),
    ("Attacco", "Attack"),
    ("Difesa", "Defence"),
    ("Livello", "Level"),
    ("Mana", "Mana"),
    ("Mana massimo", "Maximum mana"),
    ("Nuova azione", "New action"),
    ("Tipo dell'azione", "Action type"),
    ("Nuovo evento", "New event"),
    ("Tipo dell'evento", "Event type"),
    ("OK", "OK"),
    (
        "Il tipo: cliccalo per sceglierlo dalla lista; cambiandolo, i campi tornano ai valori di partenza",
        "The type: click it to choose from the list; changing it resets the fields",
    ),
    // The statistics of a finished game (`menu/stats.rs`).
    ("STATISTICHE", "STATISTICS"),
    ("STATISTICHE DELLA PARTITA", "GAME STATISTICS"),
    ("STATISTICHE MILITARI", "MILITARY"),
    ("ECONOMIA", "ECONOMY"),
    ("Durata: {}", "Duration: {}"),
    ("Punti totali: {}", "Total score: {}"),
    ("Punti medi: {}", "Average score: {}"),
    ("Vittoria", "Victory"),
    ("Sconfitta", "Defeat"),
    ("In gioco", "Playing"),
    ("Punti", "Score"),
    ("Danni inflitti", "Damage inflicted"),
    ("Danni subiti", "Damage taken"),
    ("Unità uccise", "Units killed"),
    ("Unità perse", "Units lost"),
    ("Edifici distrutti", "Buildings destroyed"),
    ("Edifici persi", "Buildings lost"),
    ("Massimo di contadini", "Max. peasants"),
    ("Massimo di torri", "Max. towers"),
    ("Torri di pietra", "Stone towers"),
    ("Oro estratto", "Gold mined"),
    ("Pietra estratta", "Stone mined"),
    ("Legna tagliata", "Wood cut"),
    ("Cibo raccolto", "Food gathered"),
    ("Oro dal commercio", "Gold traded"),
    ("Oro dal cambio", "Gold converted"),
    // The replays (`replay.rs`, `frontend/replay.rs`).
    ("SALVA REPLICA", "SAVE REPLAY"),
    ("SALVA L'ULTIMA", "SAVE LAST"),
    ("Replica salvata: {}", "Replay saved: {}"),
    ("Replica non salvata: {}", "Replay not saved: {}"),
    (
        "Scrivi un nome per la replica",
        "Type a name for the replay",
    ),
    ("Nome della replica non valido", "Invalid replay name"),
    ("Replica danneggiata", "Damaged replay"),
    ("Replica non riconosciuta", "Replay not recognized"),
    (
        "Ti manca la mappa «{}» di questa replica",
        "You are missing this replay's map, “{}”",
    ),
    (
        "Una replica non si salva come partita",
        "A replay cannot be saved as a game",
    ),
    (
        "Replica registrata con ReTzar {}",
        "Replay recorded with ReTzar {}",
    ),
    (
        "La replica si allontana dalla partita registrata: la versione del gioco o la mappa sono cambiate",
        "The replay strays from the recorded game: the game's version or the map has changed",
    ),
    ("Fine della replica", "End of the replay"),
    ("in pausa", "paused"),
    (
        "Replica {} / {} · {} · + e -: velocità · V: tutta la mappa",
        "Replay {} / {} · {} · + and -: speed · V: whole map",
    ),
    ("SCEGLI GIOCATORE: {}", "SELECT PLAYER: {}"),
    (
        "Guarda la partita con gli occhi di un altro giocatore",
        "Watch the game from another player's point of view",
    ),
    (
        "Guarda la partita con gli occhi di {}",
        "Watch the game from {}'s point of view",
    ),
    ("Pausa", "Pause"),
    ("PAUSA", "PAUSED"),
    ("Il gioco è fermo", "The game is paused"),
    ("Premi {} per riprendere", "Press {} to go on"),
    ("{} ha messo in pausa la partita", "{} paused the game"),
    ("{} ha ripreso la partita", "{} resumed the game"),
    ("Seleziona tutti gli eroi", "Select all the heroes"),
    (
        "Interrompi il lavoro e recupera le risorse",
        "Stop the work and get the resources back",
    ),
    ("Ordini", "Orders"),
    ("Tecnologie", "Technologies"),
    ("Precedente", "Previous"),
    ("Seguente", "Next"),
    ("Pagina {} di {}", "Page {} of {}"),
    (
        "Fai clic e premi il nuovo tasto dell'ordine; Esc annulla. Le cifre, F11 e F12 non si possono usare.",
        "Click and press the order's new key; Esc cancels. Digits, F11 and F12 cannot be used.",
    ),
    (
        "I tasti della mappa, della partita e degli ordini di unità ed edifici.",
        "The keys of the map, of the game and of the orders of units and buildings.",
    ),
    (
        "Sicuro di volerti arrendere? Perderai la partita.",
        "Are you sure you want to surrender? You will lose the game.",
    ),
    (
        "L'edificio sta già lavorando a un'altra ricerca",
        "The building is already working on another research",
    ),
    ("Prosciutto", "Ham"),
    ("Latte", "Milk"),
    (
        "Ti sei arreso: puoi guardare la partita e usare la chat. Per uscirne, apri il menu e premi DISCONNETTI",
        "You surrendered: you can keep watching the game and use the chat. To leave it, open the menu and press DISCONNECT",
    ),
    // The cheats typed in the chat, and the limit of catapults.
    (
        "Hai già {} catapulte: la prossima uscirà quando ne perderai una",
        "You already have {} catapults: the next one comes out when you lose one",
    ),
    (
        "Tecnologia sconosciuta, di un'altra civiltà o già scoperta: {}",
        "Technology unknown, of another civilization or already discovered: {}",
    ),
    (
        "In rete i trucchi funzionano solo quando tutti i giocatori scrivono il codice che li permette",
        "Over the network the cheats work only once every player types the code that allows them",
    ),
    (
        "{} accetta i trucchi ({} di {})",
        "{} agrees to the cheats ({} of {})",
    ),
    (
        "Trucchi attivi per tutti i giocatori",
        "Cheats are on for every player",
    ),
    // The chat for one side only (`frontend/net.rs`).
    ("agli alleati", "to the allies"),
    ("ai nemici", "to the enemies"),
    ("in privato", "in private"),
    (
        "Nessun giocatore è tuo alleato: messaggio non inviato",
        "No player is your ally: message not sent",
    ),
    (
        "Nessun giocatore è tuo nemico: messaggio non inviato",
        "No player is your enemy: message not sent",
    ),
    (
        "Scegli prima i giocatori: messaggio non inviato",
        "Choose the players first: message not sent",
    ),
    (
        "Una crociata è già in corso",
        "A crusade is already under way",
    ),
    (
        "Unità o edificio sconosciuto: {}",
        "Unknown unit or building: {}",
    ),
    ("Scrivi il trucco così: {}", "Type the cheat like this: {}"),
    (
        "I trucchi non funzionano mentre la partita è ferma",
        "Cheats do not work while the game stands still",
    ),
    (
        "Da soli i trucchi funzionano già senza codice",
        "Alone, the cheats already work without a code",
    ),
    (
        "Seleziona prima le unità o gli edifici a cui applicare il trucco",
        "First select the units or buildings the cheat is for",
    ),
    ("Non c'è una mappa successiva", "There is no next map"),
    ("Mappa: {}", "Map: {}"),
    ("Ha usato trucchi? {}", "Cheats used? {}"),
    ("Processori in uso: {}", "Processors in use: {}"),
    (
        "Processi in esecuzione: {} ({})",
        "Processes running: {} ({})",
    ),
    // The room of a network game and its settings (`menu/room.rs`).
    ("{} è uscito dalla stanza", "{} left the room"),
    (
        "In questa partita non c'è magia",
        "There is no magic in this game",
    ),
    (
        "In questa partita non si condividono le risorse",
        "Resources are not shared in this game",
    ),
    (
        "In questa partita non c'è l'assistente IA",
        "There is no AI assistant in this game",
    ),
    (
        "Luce VERDE: il giocatore è pronto. Luce ROSSA: non ancora. La partita comincia quando lo sono tutti",
        "GREEN light: the player is ready. RED light: not yet. The game starts when everybody is",
    ),
    ("Siediti in questo POSTO libero", "Take this open PLACE"),
    (
        "Chi gioca in questo POSTO: disponibile per un giocatore, il computer, o nessuno",
        "Who plays in this PLACE: open for a player, the computer, or nobody",
    ),
    (
        "Scegli il COMPORTAMENTO di questo giocatore del computer",
        "Choose the BEHAVIOR of this computer player",
    ),
    (
        "Scrivi un messaggio ai giocatori della stanza",
        "Write a message to the players in the room",
    ),
    (
        "Scegli la MAPPA e le REGOLE della partita",
        "Choose the MAP and the RULES of the game",
    ),
    ("COMINCIA la partita", "START the game"),
    ("Esci dalla stanza", "Leave the room"),
    (
        "DETTAGLI PREDEFINITI. Verde: la missione com'è, con le sue forze e le sue regole. Rosso: ognuno comincia con un castello e i contadini, e le regole le scegli tu",
        "DEFAULT DETAILS. Green: the mission as it is, with its own forces and rules. Red: everybody starts with a castle and peasants, and you choose the rules",
    ),
    (
        "SENZA NEBBIA. Verde: si vede sempre quello che succede nelle zone già esplorate. Rosso: solo dove arrivano le tue unità",
        "NO FOG. Green: you always see what happens in explored areas. Red: only where your units can see",
    ),
    (
        "ESPLORARE. Verde: la mappa si conosce tutta dall'inizio. Rosso: bisogna esplorarla",
        "EXPLORED. Green: the whole map is known from the start. Red: it must be explored",
    ),
    (
        "MASSIMO 2 CATAPULTE. Verde: ogni giocatore può avere solo 2 catapulte alla volta. Rosso: senza limite",
        "MAXIMUM 2 CATAPULTS. Green: each player can have only 2 catapults at a time. Red: no limit",
    ),
    (
        "MAGIA. Verde: si può costruire la torre magica. Rosso: niente torre magica né maghi",
        "MAGIC. Green: the mage tower can be built. Red: no mage tower and no mages",
    ),
    (
        "CONDIVIDERE LE RISORSE. Verde: gli alleati possono condividere le risorse e mandarsi tributi. Rosso: ognuno usa solo le sue",
        "SHARE RESOURCES. Green: allies can share resources and send tributes. Red: everybody uses only their own",
    ),
    (
        "TORRI NEL LIMITE DI POPOLAZIONE. Verde: ogni torre occupa un posto del limite. Rosso: le torri non contano",
        "TOWERS IN THE POPULATION LIMIT. Green: each tower takes a place of the limit. Red: towers do not count",
    ),
    (
        "ASSISTENTE IA. Verde: i giocatori possono farsi aiutare dal computer. Rosso: ognuno gioca da solo",
        "AI ASSISTANT. Green: players can have the computer help them. Red: everybody plays alone",
    ),
    (
        "RESA DELL'IA. Verde: i regni del computer si arrendono quando perdono. Rosso: combattono fino alla fine",
        "AI SURRENDER. Green: the computer's kingdoms surrender when they are losing. Red: they fight to the end",
    ),
    (
        "Servono almeno {} regni: aspetta un giocatore o aggiungi il computer",
        "At least {} kingdoms are needed: wait for a player or add the computer",
    ),
    ("Massimo 2 catapulte", "Maximum 2 catapults"),
    ("Magia", "Magic"),
    ("PRONTO", "READY"),
    ("SONO PRONTO", "I AM READY"),
    ("NON SONO PRONTO", "NOT READY"),
    ("Siediti qui", "Sit here"),
    (
        "Tutti pronti: premi GIOCA per cominciare",
        "Everybody is ready: press PLAY to start",
    ),
    (
        "Aspetta che l'ospite cominci la partita",
        "Wait for the host to start the game",
    ),
    (
        "Scegli colore, civiltà e squadra, poi premi SONO PRONTO",
        "Choose color, civilization and team, then press I AM READY",
    ),
    (
        "Passa il puntatore su un'opzione per sapere cosa fa",
        "Point at an option to learn what it does",
    ),
    (
        "La mappa scelta ha meno regni dei giocatori della stanza",
        "The chosen map has fewer kingdoms than the players in the room",
    ),
    (
        "Servono più giocatori: apri un posto o aggiungi il computer",
        "More players are needed: open a place or add the computer",
    ),
    // The room of a network game and its settings (`menu/room.rs`).
    (
        "Scegli la squadra, poi premi SONO PRONTO",
        "Choose your team, then press I AM READY",
    ),
    // The room of a network game and its settings (`menu/room.rs`).
    (
        "DETTAGLI PREDEFINITI delle regole. Verde: le regole di sempre, che non si toccano. Rosso: le scegli tu",
        "DEFAULT DETAILS of the rules. Green: the usual rules, which cannot be changed. Red: you choose them",
    ),
    (
        "VERSIONE 1.11: i costi e le forze del gioco originale",
        "VERSION 1.11: the costs and strengths of the original game",
    ),
    (
        "VERSIONE 1.13b: altri costi e altre forze per unità, edifici, ricerche e magie. Serve a tutti il file ReTzar-extra.dat",
        "VERSION 1.13b: other costs and strengths for units, buildings, research and spells. Everyone needs the file ReTzar-extra.dat",
    ),
    (
        "Per giocare la 1.13b serve il file {} accanto a ReTzar",
        "To play 1.13b the file {} must be beside ReTzar",
    ),
    (
        "La partita comincia quando tutti sono pronti",
        "The game starts when everyone is ready",
    ),
    ("Versione", "Version"),
    ("Autunno", "Autumn"),
    ("Rive del male", "Shores of Evil"),
    ("Valle desertica", "Desert Valley"),
    ("Prateria (nuova)", "Grassland (new)"),
    ("Altopiano", "Plateau"),
    ("Inverno (nuovo)", "Winter (new)"),
    ("Terre desolate", "Wasteland"),
    // The room of a network game and its settings (`menu/room.rs`).
    ("Come vuoi giocare?", "How do you want to play?"),
    ("ONLINE", "ONLINE"),
    ("TCP/IP", "TCP/IP"),
    ("TORNA ALLA PARTITA", "BACK TO THE GAME"),
    (
        "Crea una partita o entra in quelle degli altri con un clic. Senza indirizzi IP, porte, Hamachi o Radmin VPN.",
        "Create a game or join the others' with one click. No IP addresses, ports, Hamachi or Radmin VPN.",
    ),
    (
        "Rete locale, Hamachi, Radmin VPN o un indirizzo che conosci: uno avvia il server e gli altri scrivono il suo IP.",
        "Local network, Hamachi, Radmin VPN or an address you know: one starts the server and the others write its IP.",
    ),
    (
        "Hai una partita interrotta: «{}». Puoi tornarci finché gli altri giocano.",
        "You have an interrupted game: “{}”. You can return while the others play.",
    ),
    ("Codice d'invito", "Invitation code"),
    ("ENTRA CON IL CODICE", "JOIN BY CODE"),
    ("AGGIORNA", "REFRESH"),
    ("completa", "full"),
    ("in attesa", "waiting"),
    (
        "Non ci sono partite disponibili: creane una",
        "There are no games available: create one",
    ),
    ("Ricerca delle partite…", "Searching for games…"),
    ("Creata da {} min", "Created {} min ago"),
    ("Partita pubblica", "Public game"),
    ("Partita privata", "Private game"),
    ("MAPPA E REGOLE", "MAP AND RULES"),
    ("Mappa e regole", "Map and rules"),
    ("Nome della partita", "Name of the game"),
    (
        "Non compare nell'elenco: si entra solo con il codice d'invito, che vedrai nella stanza.",
        "It is not in the list: only the invitation code leads in. You will see it in the room.",
    ),
    (
        "Compare nell'elenco: può entrare chiunque finché c'è posto.",
        "It is in the list: anyone may come in while there is room.",
    ),
    ("{} (codice {})", "{} (code {})"),
    (
        "Connessione al servizio online…",
        "Connecting to the online service…",
    ),
    ("Ritorno a «{}»…", "Returning to “{}”…"),
    (
        "{} ha perso la connessione: lo si aspetta per {} secondi",
        "{} lost the connection: waiting for up to {} seconds",
    ),
    (
        "La partita prosegue senza {}, che può ancora tornare",
        "The game goes on without {}, who may still return",
    ),
    ("{} è tornato nella partita", "{} is back in the game"),
    ("Connessione ristabilita", "Connection restored"),
    (
        "La tua partita non era più uguale alle altre: la si corregge",
        "Your game was no longer the same as the others': correcting it",
    ),
    (
        "Si riceve la partita degli altri giocatori…",
        "Receiving the other players' game…",
    ),
    (
        "La partita è di nuovo uguale per tutti",
        "The game is the same for everyone again",
    ),
    (
        "Connessione persa: si cerca di tornare alla partita…",
        "Connection lost: trying to return to the game…",
    ),
    (
        "Non si può tornare alla partita: {}",
        "You cannot return to the game: {}",
    ),
    (
        "Il servizio online non è raggiungibile: {}",
        "The online service cannot be reached: {}",
    ),
    ("La partita è finita", "The game is over"),
    ("L'ospite ha chiuso la stanza", "The host closed the room"),
    (
        "Il servizio delle partite (relay) non è disponibile: riprova più tardi",
        "The game service (relay) is not available: try again later",
    ),
    (
        "Il servizio delle partite (relay) non risponde: riprova",
        "The game service (relay) does not answer: try again",
    ),
    (
        "Il servizio delle partite (relay) è pieno: riprova più tardi",
        "The game service (relay) is full: try again later",
    ),
    (
        "Non si raggiunge il servizio delle partite (relay)",
        "The game service (relay) cannot be reached",
    ),
    (
        "Il permesso per entrare nella partita non è valido o è scaduto",
        "The permission to enter the game is not valid or has expired",
    ),
    (
        "Questa copia del gioco non ha ancora un server per le partite online",
        "This copy of the game has no server for online games yet",
    ),
    (
        "nessun server risponde a quell'indirizzo e porta",
        "no server answers at that address and port",
    ),
    (
        "il server non risponde (tempo scaduto)",
        "the server does not answer (time out)",
    ),
    (
        "indirizzo non trovato",
        "address not found; check the address and the Internet connection",
    ),
    (
        "nessuna connessione di rete verso il server",
        "there is no network connection to the server",
    ),
    (
        "il server non è quello atteso (certificato non valido)",
        "the server is not the expected one (invalid certificate)",
    ),
    // The high definition menus (`menu/definitive.rs`).
    ("GIOCATORE SINGOLO", "SINGLE PLAYER"),
    ("MULTIGIOCATORE", "MULTIPLAYER"),
    ("GIOCATORI", "PLAYERS"),
    ("CIVILTÀ", "CIVILIZATION"),
    ("SQUADRA", "TEAM"),
    ("CHAT", "CHAT"),
    (
        "Non c'è niente da caricare qui",
        "There is nothing to load here",
    ),
    ("Menu", "Menus"),
    (
        "I menu ad alta definizione o quelli del gioco originale. In partita cambiano solo le opzioni, i salvataggi e le statistiche.",
        "The high definition menus or those of the original game. During a game only the options, the saves and the statistics change.",
    ),
    (
        "I contadini senza lavoro cercano da soli qualcosa da fare vicino al magazzino appena costruito.",
        "Peasants without work look by themselves for something to do near the storehouse they have just built.",
    ),
    (
        "Le mura e le torri fermano la cavalleria: porta le catapulte prima dell'assalto.",
        "Walls and towers stop cavalry: bring the catapults before the assault.",
    ),
    (
        "I sacerdoti curano le truppe ferite: tienili dietro la prima linea.",
        "Priests heal wounded troops: keep them behind the front line.",
    ),
    (
        "La nebbia nasconde i nemici: manda un esploratore prima dell'esercito.",
        "The fog hides the enemy: send a scout ahead of the army.",
    ),
    (
        "Ogni eroe può portare oggetti: raccogli quelli che trovi sulla mappa.",
        "Every hero can carry items: pick up those you find on the map.",
    ),
    (
        "Con Ctrl e un numero formi un gruppo; con il solo numero lo richiami.",
        "Ctrl and a number make a group; the number alone calls it back.",
    ),
    // The room of a network game and its settings (`menu/room.rs`).
    (
        "Questo codice d'invito non è di nessuna partita",
        "No game has this invitation code",
    ),
    // The ranking of the online mode (`menu/ranking.rs`, `net/ranking.rs`).
    ("CLASSIFICA", "RANKING"),
    ("Classifica", "Ranking"),
    ("LA TUA SCHEDA", "YOUR PAGE"),
    ("1 contro 1", "1 vs 1"),
    ("A squadre", "Teams"),
    ("Vinte", "Won"),
    ("Perse", "Lost"),
    ("Si chiede la classifica…", "Asking for the ranking…"),
    (
        "Nessuno ha ancora giocato: la prima partita apre la classifica",
        "Nobody has played yet: the first game opens the ranking",
    ),
    (
        "La tua posizione: {} di {}, con {} punti",
        "Your place: {} of {}, with {} points",
    ),
    (
        "Contano le partite online su mappa casuale, senza computer: 1 contro 1 o due squadre uguali",
        "Online games on a random map without computers count: 1 vs 1 or two equal teams",
    ),
    ("Partite classificate: {}", "Ranked games: {}"),
    ("Tempo di gioco: {}", "Time played: {}"),
    ("Ha giocato anche come: {}", "Also known as: {}"),
    ("Non ha ancora giocato", "No games yet"),
    (
        "Posizione {}: {} punti (massimo {})",
        "Place {}: {} points (best {})",
    ),
    ("Vinte {}, perse {} ({})", "Won {}, lost {} ({})"),
    (
        "MEDIA PER MINUTO DI GIOCO",
        "AVERAGE FOR EACH MINUTE PLAYED",
    ),
    ("ULTIME PARTITE", "LATEST GAMES"),
    ("contro {}", "against {}"),
    ("Classifica: {} ({})", "Ranking: {} ({})"),
    ("Classifica {}: {} punti ({})", "Ranking {}: {} points ({})"),
    (
        "La partita non conta per la classifica: {}",
        "The game does not count for the ranking: {}",
    ),
    (
        "Questo giocatore non è in classifica",
        "This player is not in the ranking",
    ),
    ("No ({})", "No ({})"),
    ("solo le mappe casuali", "random maps only"),
    ("gioca il computer", "the computer plays"),
    ("un giocatore non ha una chiave", "a player has no key"),
    ("lo stesso giocatore due volte", "the same player twice"),
    ("mancano giocatori", "players are missing"),
    ("tutti nella stessa squadra", "all in the same team"),
    ("servono due squadre uguali", "two equal teams are needed"),
    ("nessuno ha vinto da solo", "nobody won alone"),
    ("un giocatore non è mai entrato", "a player never came in"),
    (
        "è durata meno di due minuti",
        "it lasted less than two minutes",
    ),
    ("si sono usati i trucchi", "the cheats were used"),
    (
        "i giocatori non vedono lo stesso risultato",
        "the players do not see the same result",
    ),
    (
        "si è persa la connessione di tutti",
        "everybody lost the connection",
    ),
    // The computer that learns from the player (`gameplay/ai/mimic.rs`).
    ("Il rivale impara da te", "The rival learns from you"),
    (
        "Nelle partite per un giocatore il computer osserva come giochi e ti imita, anche nelle partite dopo. Vale dalla prossima partita.",
        "In single-player games the computer watches how you play and imitates you, in later games too. Applies from the next game.",
    ),
    (
        "Il rivale ha studiato le tue partite: {}",
        "The rival has studied your games: {}",
    ),
];

/// The catalog of ReTzar's own texts in a language translated by this
/// version: pairs of the Italian, exactly as written in the code, and its
/// translation, in the form of the missions' catalogs.
pub fn catalog(language: super::Language) -> Option<&'static str> {
    use super::Language::*;
    Some(match language {
        French => include_str!("../../languages/fr/own.txt"),
        German => include_str!("../../languages/de/own.txt"),
        Spanish => include_str!("../../languages/es/own.txt"),
        Polish => include_str!("../../languages/pl/own.txt"),
        Portuguese => include_str!("../../languages/pt/own.txt"),
        Chinese => include_str!("../../languages/zh/own.txt"),
        Italian | English => return None,
    })
}
