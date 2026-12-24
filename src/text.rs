//! Everything the launcher says, in the languages it speaks.
//!
//! A language is one [`Text`]. Leaving a sentence out does not compile.

use conchiglia_core::nds::Language;

macro_rules! texts {
    ($($name:ident),* $(,)?) => {
        /// `{}` stands for a value: see [`fill`].
        pub struct Text { $(pub $name: &'static str),* }

        #[cfg(test)]
        impl Text {
            fn all(&self) -> Vec<(&'static str, &'static str)> {
                vec![$((stringify!($name), self.$name)),*]
            }
        }
    };
}

texts! {
    // Choosing the folder
    choose_folder, folder_help, folder_missing, no_folders, roms_here, use_folder, open,
    // The games
    reading, no_games, unreadable, save_yes, save_no, play, by_title, by_recent,
    // Deleting one
    delete, delete_ask, delete_frees, delete_keeps, delete_hold, delete_failed, cancel,
    // Settings
    settings, folder, language, automatic, sounds, on, off, reload, change,
    // Settings of a single game
    tweaks, auto, region, region_console, japan, usa, europe, australia, china,
    korea, chinese, korean, dsi_mode, forced, boost_cpu, boost_vram, card_read_dma, async_card_read,
    minimal, full, save_slot, buttons, changed, tweaks_reset, buttons_reset, up, down, left, right,
    widescreen, wide_no_patch, wide_luma, wide_module, cheats, cheats_missing, cheats_none,
    cheats_many, cheats_failed, tweaks_homebrew, preparing,
    // Homebrew
    homebrew,
    // Sharing the saves
    cloud, cloud_server, cloud_user, cloud_token, cloud_now, cloud_missing, cloud_scan,
    cloud_scan_how, cloud_scan_focus, cloud_scan_wrong, cloud_camera, cloud_working,
    cloud_done, cloud_replaced, cloud_same, cloud_failed, cloud_anyway, cloud_offline,
    cloud_unreachable, cloud_denied, cloud_full, cloud_untrusted, cloud_stopped,
    // Installing nds-bootstrap
    install_ask, install_why, install, installing, install_failed,
    // Everywhere
    back, quit, close,
    // Errors
    launch_failed, folder_failed, not_saved,
}

const ENGLISH: Text = Text {
    choose_folder: "Choose the games folder",
    folder_help: "Games are searched in this folder and in all the folders inside it.",
    folder_missing: "The games folder is no longer there. Choose it again.",
    no_folders: "No folders in here",
    roms_here: "DS games in here: {}",
    use_folder: "Use this",
    open: "Open",
    reading: "Reading the games",
    no_games: "There are no games in this folder. You can change it in the settings.",
    unreadable: "Files that could not be read: {}",
    save_yes: "Has a save file",
    save_no: "No save file",
    play: "Play",
    by_title: "A–Z",
    by_recent: "Recent",
    delete: "Delete",
    delete_ask: "Delete this game?",
    delete_frees: "It frees {} MB and cannot be undone.",
    delete_keeps: "The save file stays on the SD card.",
    delete_hold: "Hold to delete",
    delete_failed: "The game could not be deleted: {}",
    cancel: "Cancel",
    settings: "Settings",
    folder: "Games folder",
    language: "Language",
    automatic: "Automatic",
    sounds: "Sounds",
    on: "On",
    off: "Off",
    reload: "Read all games again",
    change: "Change",
    tweaks: "Game settings",
    auto: "Auto",
    region: "Region",
    region_console: "Console",
    japan: "Japan",
    usa: "USA",
    europe: "Europe",
    australia: "Australia",
    china: "China",
    korea: "Korea",
    chinese: "Chinese",
    korean: "Korean",
    dsi_mode: "DSi mode",
    forced: "Forced",
    boost_cpu: "Faster processor",
    boost_vram: "DSi video memory",
    card_read_dma: "Card reads by DMA",
    async_card_read: "Asynchronous reads",
    minimal: "Minimal",
    full: "Full",
    save_slot: "Save number",
    buttons: "Buttons",
    changed: "Changed",
    tweaks_reset: "Back to automatic",
    buttons_reset: "Reset the buttons",
    up: "Up",
    down: "Down",
    left: "Left",
    right: "Right",
    homebrew: "Show homebrew",
    tweaks_homebrew: "Homebrew has no settings of its own.",
    widescreen: "Wide screen",
    wide_no_patch: "There is no wide screen patch for this game. Turn it off in the game settings to play.",
    wide_luma: "The wide screen needs the option \"Enable loading external FIRMs and modules\" of Luma3DS.",
    wide_module: "The wide screen needs Widescreen.cxi in 3ds/conchiglia/widescreen.",
    cheats: "Cheats",
    cheats_missing: "Cheats need the database usrcheat.dat in 3ds/conchiglia.",
    cheats_none: "The database has no cheats for this version of the game.",
    cheats_many: "Too many cheats are on. Turn some off to play.",
    cheats_failed: "The cheats could not be read: {}",
    cloud: "Shared saves",
    cloud_server: "Server",
    cloud_user: "User",
    cloud_token: "Token",
    cloud_now: "Synchronize now",
    cloud_missing: "First scan the QR code of your Conchiglia Cloud page, or fill in the server, the user and the token.",
    cloud_scan: "Scan the QR code",
    cloud_scan_how: "Point the outer camera at the QR code on your Conchiglia Cloud page.",
    cloud_scan_focus: "It has to be in focus: about 20 cm away.",
    cloud_scan_wrong: "That is not a code of Conchiglia Cloud.",
    cloud_camera: "The camera does not work ({}).",
    cloud_working: "Synchronizing the saves. Hold B to stop.",
    cloud_done: "Saves sent: {}. Received: {}.",
    cloud_replaced: "Replaced by newer ones, and kept as .bak: {}.",
    cloud_same: "The saves are up to date.",
    cloud_failed: "The saves were not synchronized: {}",
    cloud_anyway: "Press A again to play with the save on this console.",
    cloud_offline: "The console is not connected.",
    cloud_unreachable: "The server does not answer ({}).",
    cloud_denied: "The server refused the user or the token.",
    cloud_full: "The server accepts no more games. Those already there are shared.",
    cloud_untrusted: "The answer is not from our server.",
    cloud_stopped: "Stopped.",
    preparing: "Creating the save file. It may take a while.",
    install_ask: "Install nds-bootstrap?",
    install_why: "It runs the games. It goes in the memory of the console, without an icon in the HOME menu.",
    install: "Install",
    installing: "Installing. Do not turn off the console.",
    install_failed: "nds-bootstrap could not be installed: {}",
    back: "Back",
    quit: "Quit",
    close: "OK",
    launch_failed: "The game could not be started: {}",
    folder_failed: "The folder could not be opened: {}",
    not_saved: "The settings could not be saved: {}",
};

const ITALIAN: Text = Text {
    choose_folder: "Scegli la cartella dei giochi",
    folder_help: "I giochi vengono cercati in questa cartella e in tutte quelle al suo interno.",
    folder_missing: "La cartella dei giochi non c'è più. Sceglila di nuovo.",
    no_folders: "Nessuna cartella qui dentro",
    roms_here: "Giochi DS qui dentro: {}",
    use_folder: "Usa questa",
    open: "Apri",
    reading: "Leggo i giochi",
    no_games: "In questa cartella non ci sono giochi. Puoi cambiarla dalle impostazioni.",
    unreadable: "File che non è stato possibile leggere: {}",
    save_yes: "Con salvataggio",
    save_no: "Nessun salvataggio",
    play: "Gioca",
    by_title: "A–Z",
    by_recent: "Recenti",
    delete: "Elimina",
    delete_ask: "Eliminare questo gioco?",
    delete_frees: "Si liberano {} MB. Non si può annullare.",
    delete_keeps: "Il salvataggio resta sulla scheda SD.",
    delete_hold: "Tieni premuto",
    delete_failed: "Non è stato possibile eliminare il gioco: {}",
    cancel: "Annulla",
    settings: "Impostazioni",
    folder: "Cartella dei giochi",
    language: "Lingua",
    automatic: "Automatica",
    sounds: "Suoni",
    on: "Sì",
    off: "No",
    reload: "Rileggi tutti i giochi",
    change: "Modifica",
    tweaks: "Opzioni del gioco",
    auto: "Auto",
    region: "Regione",
    region_console: "Console",
    japan: "Giappone",
    usa: "USA",
    europe: "Europa",
    australia: "Australia",
    china: "Cina",
    korea: "Corea",
    chinese: "Cinese",
    korean: "Coreano",
    dsi_mode: "Modalità DSi",
    forced: "Forzata",
    boost_cpu: "Processore veloce",
    boost_vram: "Memoria video DSi",
    card_read_dma: "Lettura DMA",
    async_card_read: "Lettura asincrona",
    minimal: "Minima",
    full: "Completa",
    save_slot: "Numero del salvataggio",
    buttons: "Pulsanti",
    changed: "Modificati",
    tweaks_reset: "Torna ad automatico",
    buttons_reset: "Ripristina i pulsanti",
    up: "Su",
    down: "Giù",
    left: "Sinistra",
    right: "Destra",
    homebrew: "Mostra homebrew",
    tweaks_homebrew: "Gli homebrew non hanno opzioni proprie.",
    widescreen: "Schermo largo",
    wide_no_patch: "Non c'è una modifica per lo schermo largo per questo gioco. Disattivalo nelle opzioni del gioco per giocare.",
    wide_luma: "Lo schermo largo richiede l'opzione \"Enable loading external FIRMs and modules\" di Luma3DS.",
    wide_module: "Per lo schermo largo serve Widescreen.cxi in 3ds/conchiglia/widescreen.",
    cheats: "Trucchi",
    cheats_missing: "Per i trucchi serve il database usrcheat.dat in 3ds/conchiglia.",
    cheats_none: "Il database non ha trucchi per questa versione del gioco.",
    cheats_many: "Ci sono troppi trucchi attivi. Disattivane alcuni per giocare.",
    cheats_failed: "Non è stato possibile leggere i trucchi: {}",
    cloud: "Salvataggi condivisi",
    cloud_server: "Server",
    cloud_user: "Utente",
    cloud_token: "Token",
    cloud_now: "Sincronizza ora",
    cloud_missing: "Prima scansiona il codice QR della tua pagina Conchiglia Cloud, o inserisci server, utente e token.",
    cloud_scan: "Scansiona il codice QR",
    cloud_scan_how: "Inquadra con la fotocamera esterna il codice QR della tua pagina Conchiglia Cloud.",
    cloud_scan_focus: "Deve essere a fuoco: a circa 20 cm.",
    cloud_scan_wrong: "Non è un codice di Conchiglia Cloud.",
    cloud_camera: "La fotocamera non funziona ({}).",
    cloud_working: "Sincronizzo i salvataggi. Tieni premuto B per fermare.",
    cloud_done: "Salvataggi inviati: {}. Ricevuti: {}.",
    cloud_replaced: "Sostituiti da altri più recenti, e conservati come .bak: {}.",
    cloud_same: "I salvataggi sono aggiornati.",
    cloud_failed: "Salvataggi non sincronizzati: {}",
    cloud_anyway: "Premi di nuovo A per giocare con il salvataggio di questa console.",
    cloud_offline: "La console non è connessa.",
    cloud_unreachable: "Il server non risponde ({}).",
    cloud_denied: "Il server ha rifiutato l'utente o il token.",
    cloud_full: "Il server non accetta altri giochi. Quelli già presenti sono condivisi.",
    cloud_untrusted: "La risposta non viene dal nostro server.",
    cloud_stopped: "Interrotto.",
    preparing: "Creazione del salvataggio. Può richiedere un po' di tempo.",
    install_ask: "Installare nds-bootstrap?",
    install_why: "Serve per avviare i giochi. Va nella memoria interna della console, senza icona nel menu HOME.",
    install: "Installa",
    installing: "Installazione in corso. Non spegnere la console.",
    install_failed: "Non è stato possibile installare nds-bootstrap: {}",
    back: "Indietro",
    quit: "Esci",
    close: "OK",
    launch_failed: "Non è stato possibile avviare il gioco: {}",
    folder_failed: "Non è stato possibile aprire la cartella: {}",
    not_saved: "Non è stato possibile salvare le impostazioni: {}",
};

const FRENCH: Text = Text {
    choose_folder: "Choisissez le dossier des jeux",
    folder_help: "Les jeux sont recherchés dans ce dossier et dans tous ses sous-dossiers.",
    folder_missing: "Le dossier des jeux n'existe plus. Choisissez-le à nouveau.",
    no_folders: "Aucun dossier ici",
    roms_here: "Jeux DS ici : {}",
    use_folder: "Utiliser",
    open: "Ouvrir",
    reading: "Lecture des jeux",
    no_games: "Il n'y a aucun jeu dans ce dossier. Vous pouvez en changer dans les paramètres.",
    unreadable: "Fichiers illisibles : {}",
    save_yes: "Avec sauvegarde",
    save_no: "Aucune sauvegarde",
    play: "Jouer",
    by_title: "A–Z",
    by_recent: "Récents",
    delete: "Supprimer",
    delete_ask: "Supprimer ce jeu ?",
    delete_frees: "Libère {} Mo. C'est irréversible.",
    delete_keeps: "La sauvegarde reste sur la carte SD.",
    delete_hold: "Maintenir",
    delete_failed: "Le jeu n'a pas pu être supprimé : {}",
    cancel: "Annuler",
    settings: "Paramètres",
    folder: "Dossier des jeux",
    language: "Langue",
    automatic: "Automatique",
    sounds: "Sons",
    on: "Oui",
    off: "Non",
    reload: "Relire tous les jeux",
    change: "Modifier",
    tweaks: "Options du jeu",
    auto: "Auto",
    region: "Région",
    region_console: "Console",
    japan: "Japon",
    usa: "USA",
    europe: "Europe",
    australia: "Australie",
    china: "Chine",
    korea: "Corée",
    chinese: "Chinois",
    korean: "Coréen",
    dsi_mode: "Mode DSi",
    forced: "Forcé",
    boost_cpu: "Processeur rapide",
    boost_vram: "Mémoire vidéo DSi",
    card_read_dma: "Lecture DMA",
    async_card_read: "Lecture asynchrone",
    minimal: "Minimale",
    full: "Complète",
    save_slot: "Numéro de sauvegarde",
    buttons: "Boutons",
    changed: "Modifiés",
    tweaks_reset: "Tout remettre en auto",
    buttons_reset: "Rétablir les boutons",
    up: "Haut",
    down: "Bas",
    left: "Gauche",
    right: "Droite",
    homebrew: "Afficher le homebrew",
    tweaks_homebrew: "Le homebrew n'a pas d'options propres.",
    widescreen: "Écran large",
    wide_no_patch: "Il n'y a pas de patch écran large pour ce jeu. Désactivez-le dans les options du jeu pour jouer.",
    wide_luma: "L'écran large demande l'option \"Enable loading external FIRMs and modules\" de Luma3DS.",
    wide_module: "L'écran large demande Widescreen.cxi dans 3ds/conchiglia/widescreen.",
    cheats: "Codes de triche",
    cheats_missing: "Les codes demandent la base usrcheat.dat dans 3ds/conchiglia.",
    cheats_none: "La base n'a pas de codes pour cette version du jeu.",
    cheats_many: "Trop de codes sont activés. Désactivez-en pour jouer.",
    cheats_failed: "Les codes n'ont pas pu être lus : {}",
    cloud: "Sauvegardes partagées",
    cloud_server: "Serveur",
    cloud_user: "Utilisateur",
    cloud_token: "Jeton",
    cloud_now: "Synchroniser",
    cloud_missing: "Scannez d'abord le code QR de votre page Conchiglia Cloud, ou indiquez le serveur, l'utilisateur et le jeton.",
    cloud_scan: "Scanner le code QR",
    cloud_scan_how: "Visez avec l'appareil photo extérieur le code QR de votre page Conchiglia Cloud.",
    cloud_scan_focus: "Il doit être net : à environ 20 cm.",
    cloud_scan_wrong: "Ce n'est pas un code de Conchiglia Cloud.",
    cloud_camera: "L'appareil photo ne marche pas ({}).",
    cloud_working: "Synchronisation des sauvegardes. Maintenez B pour arrêter.",
    cloud_done: "Sauvegardes envoyées : {}. Reçues : {}.",
    cloud_replaced: "Remplacées par de plus récentes, et gardées en .bak : {}.",
    cloud_same: "Les sauvegardes sont à jour.",
    cloud_failed: "Sauvegardes non synchronisées : {}",
    cloud_anyway: "Appuyez encore sur A pour jouer avec la sauvegarde de cette console.",
    cloud_offline: "La console n'est pas connectée.",
    cloud_unreachable: "Le serveur ne répond pas ({}).",
    cloud_denied: "Le serveur a refusé l'utilisateur ou le jeton.",
    cloud_full: "Le serveur n'accepte plus d'autres jeux. Ceux qui y sont déjà sont partagés.",
    cloud_untrusted: "La réponse ne vient pas de notre serveur.",
    cloud_stopped: "Arrêté.",
    preparing: "Création de la sauvegarde. Cela peut prendre du temps.",
    install_ask: "Installer nds-bootstrap ?",
    install_why: "Il sert à lancer les jeux. Il va dans la mémoire de la console, sans icône dans le menu HOME.",
    install: "Installer",
    installing: "Installation en cours. N'éteignez pas la console.",
    install_failed: "nds-bootstrap n'a pas pu être installé : {}",
    back: "Retour",
    quit: "Quitter",
    close: "OK",
    launch_failed: "Impossible de lancer le jeu : {}",
    folder_failed: "Impossible d'ouvrir le dossier : {}",
    not_saved: "Impossible d'enregistrer les paramètres : {}",
};

const GERMAN: Text = Text {
    choose_folder: "Spieleordner auswählen",
    folder_help: "Spiele werden in diesem Ordner und allen Unterordnern gesucht.",
    folder_missing: "Der Spieleordner ist nicht mehr da. Bitte neu auswählen.",
    no_folders: "Keine Ordner vorhanden",
    roms_here: "DS-Spiele hier: {}",
    use_folder: "Verwenden",
    open: "Öffnen",
    reading: "Spiele werden gelesen",
    no_games: "In diesem Ordner sind keine Spiele. Du kannst ihn in den Einstellungen ändern.",
    unreadable: "Nicht lesbare Dateien: {}",
    save_yes: "Mit Spielstand",
    save_no: "Kein Spielstand",
    play: "Spielen",
    by_title: "A–Z",
    by_recent: "Zuletzt",
    delete: "Löschen",
    delete_ask: "Dieses Spiel löschen?",
    delete_frees: "Gibt {} MB frei, unwiderruflich.",
    delete_keeps: "Der Spielstand bleibt auf der SD-Karte.",
    delete_hold: "Gedrückt halten",
    delete_failed: "Das Spiel konnte nicht gelöscht werden: {}",
    cancel: "Abbrechen",
    settings: "Optionen",
    folder: "Spieleordner",
    language: "Sprache",
    automatic: "Automatisch",
    sounds: "Töne",
    on: "An",
    off: "Aus",
    reload: "Alle Spiele neu einlesen",
    change: "Ändern",
    tweaks: "Spieloptionen",
    auto: "Auto",
    region: "Region",
    region_console: "Konsole",
    japan: "Japan",
    usa: "USA",
    europe: "Europa",
    australia: "Australien",
    china: "China",
    korea: "Korea",
    chinese: "Chinesisch",
    korean: "Koreanisch",
    dsi_mode: "DSi-Modus",
    forced: "Erzwungen",
    boost_cpu: "Schneller Prozessor",
    boost_vram: "DSi-Videospeicher",
    card_read_dma: "Lesen per DMA",
    async_card_read: "Asynchrones Lesen",
    minimal: "Minimal",
    full: "Vollständig",
    save_slot: "Spielstand Nummer",
    buttons: "Tasten",
    changed: "Geändert",
    tweaks_reset: "Alles auf automatisch",
    buttons_reset: "Tasten zurücksetzen",
    up: "Oben",
    down: "Unten",
    left: "Links",
    right: "Rechts",
    homebrew: "Homebrew anzeigen",
    tweaks_homebrew: "Homebrew hat keine eigenen Optionen.",
    widescreen: "Breitbild",
    wide_no_patch: "Für dieses Spiel gibt es keinen Breitbild-Patch. Schalte Breitbild in den Optionen des Spiels aus.",
    wide_luma: "Breitbild braucht die Option \"Enable loading external FIRMs and modules\" von Luma3DS.",
    wide_module: "Breitbild braucht Widescreen.cxi in 3ds/conchiglia/widescreen.",
    cheats: "Cheats",
    cheats_missing: "Cheats brauchen die Datenbank usrcheat.dat in 3ds/conchiglia.",
    cheats_none: "Die Datenbank hat keine Cheats für diese Version des Spiels.",
    cheats_many: "Zu viele Cheats sind an. Schalte einige aus, um zu spielen.",
    cheats_failed: "Die Cheats konnten nicht gelesen werden: {}",
    cloud: "Geteilte Spielstände",
    cloud_server: "Server",
    cloud_user: "Benutzer",
    cloud_token: "Token",
    cloud_now: "Jetzt abgleichen",
    cloud_missing: "Scanne zuerst den QR-Code deiner Conchiglia-Cloud-Seite, oder gib Server, Benutzer und Token ein.",
    cloud_scan: "QR-Code scannen",
    cloud_scan_how: "Richte die äußere Kamera auf den QR-Code deiner Conchiglia-Cloud-Seite.",
    cloud_scan_focus: "Er muss scharf sein: etwa 20 cm entfernt.",
    cloud_scan_wrong: "Das ist kein Code von Conchiglia Cloud.",
    cloud_camera: "Die Kamera funktioniert nicht ({}).",
    cloud_working: "Spielstände werden abgeglichen. Zum Anhalten B gedrückt halten.",
    cloud_done: "Spielstände gesendet: {}. Empfangen: {}.",
    cloud_replaced: "Durch neuere ersetzt und als .bak behalten: {}.",
    cloud_same: "Die Spielstände sind aktuell.",
    cloud_failed: "Spielstände nicht abgeglichen: {}",
    cloud_anyway: "Drücke noch einmal A, um mit dem Spielstand dieser Konsole zu spielen.",
    cloud_offline: "Die Konsole ist nicht verbunden.",
    cloud_unreachable: "Der Server antwortet nicht ({}).",
    cloud_denied: "Der Server hat Benutzer oder Token abgelehnt.",
    cloud_full: "Der Server nimmt keine weiteren Spiele an. Die vorhandenen werden geteilt.",
    cloud_untrusted: "Die Antwort kommt nicht von unserem Server.",
    cloud_stopped: "Angehalten.",
    preparing: "Der Spielstand wird erstellt. Das kann etwas dauern.",
    install_ask: "nds-bootstrap installieren?",
    install_why: "Es startet die Spiele. Es kommt in den Speicher der Konsole, ohne Symbol im HOME-Menü.",
    install: "Installieren",
    installing: "Wird installiert. Konsole nicht ausschalten.",
    install_failed: "nds-bootstrap konnte nicht installiert werden: {}",
    back: "Zurück",
    quit: "Beenden",
    close: "OK",
    launch_failed: "Das Spiel konnte nicht gestartet werden: {}",
    folder_failed: "Der Ordner konnte nicht geöffnet werden: {}",
    not_saved: "Die Einstellungen konnten nicht gespeichert werden: {}",
};

const SPANISH: Text = Text {
    choose_folder: "Elige la carpeta de los juegos",
    folder_help: "Los juegos se buscan en esta carpeta y en todas las que contiene.",
    folder_missing: "La carpeta de los juegos ya no existe. Elígela de nuevo.",
    no_folders: "No hay carpetas aquí",
    roms_here: "Juegos de DS aquí: {}",
    use_folder: "Usar esta",
    open: "Abrir",
    reading: "Leyendo los juegos",
    no_games: "No hay juegos en esta carpeta. Puedes cambiarla en los ajustes.",
    unreadable: "Archivos que no se han podido leer: {}",
    save_yes: "Con partida guardada",
    save_no: "Sin partida guardada",
    play: "Jugar",
    by_title: "A–Z",
    by_recent: "Recientes",
    delete: "Eliminar",
    delete_ask: "¿Eliminar este juego?",
    delete_frees: "Libera {} MB. No se puede deshacer.",
    delete_keeps: "La partida guardada no se borra.",
    delete_hold: "Mantener pulsado",
    delete_failed: "No se ha podido eliminar el juego: {}",
    cancel: "Cancelar",
    settings: "Ajustes",
    folder: "Carpeta de los juegos",
    language: "Idioma",
    automatic: "Automático",
    sounds: "Sonidos",
    on: "Sí",
    off: "No",
    reload: "Volver a leer los juegos",
    change: "Cambiar",
    tweaks: "Ajustes del juego",
    auto: "Auto",
    region: "Región",
    region_console: "Consola",
    japan: "Japón",
    usa: "EE. UU.",
    europe: "Europa",
    australia: "Australia",
    china: "China",
    korea: "Corea",
    chinese: "Chino",
    korean: "Coreano",
    dsi_mode: "Modo DSi",
    forced: "Forzado",
    boost_cpu: "Procesador rápido",
    boost_vram: "Memoria de vídeo DSi",
    card_read_dma: "Lectura DMA",
    async_card_read: "Lectura asíncrona",
    minimal: "Mínima",
    full: "Completa",
    save_slot: "Número de partida",
    buttons: "Botones",
    changed: "Cambiados",
    tweaks_reset: "Volver a automático",
    buttons_reset: "Restablecer los botones",
    up: "Arriba",
    down: "Abajo",
    left: "Izquierda",
    right: "Derecha",
    homebrew: "Mostrar homebrew",
    tweaks_homebrew: "El homebrew no tiene ajustes propios.",
    widescreen: "Pantalla ancha",
    wide_no_patch: "No hay parche de pantalla ancha para este juego. Desactívala en los ajustes del juego para jugar.",
    wide_luma: "La pantalla ancha necesita la opción \"Enable loading external FIRMs and modules\" de Luma3DS.",
    wide_module: "La pantalla ancha necesita Widescreen.cxi en 3ds/conchiglia/widescreen.",
    cheats: "Trucos",
    cheats_missing: "Los trucos necesitan la base de datos usrcheat.dat en 3ds/conchiglia.",
    cheats_none: "La base de datos no tiene trucos para esta versión del juego.",
    cheats_many: "Hay demasiados trucos activos. Desactiva algunos para jugar.",
    cheats_failed: "No se han podido leer los trucos: {}",
    cloud: "Partidas compartidas",
    cloud_server: "Servidor",
    cloud_user: "Usuario",
    cloud_token: "Token",
    cloud_now: "Sincronizar ahora",
    cloud_missing: "Primero escanea el código QR de tu página de Conchiglia Cloud, o indica el servidor, el usuario y el token.",
    cloud_scan: "Escanear el código QR",
    cloud_scan_how: "Apunta con la cámara exterior al código QR de tu página de Conchiglia Cloud.",
    cloud_scan_focus: "Tiene que estar enfocado: a unos 20 cm.",
    cloud_scan_wrong: "No es un código de Conchiglia Cloud.",
    cloud_camera: "La cámara no funciona ({}).",
    cloud_working: "Sincronizando las partidas. Mantén B para parar.",
    cloud_done: "Partidas enviadas: {}. Recibidas: {}.",
    cloud_replaced: "Sustituidas por otras más recientes y guardadas como .bak: {}.",
    cloud_same: "Las partidas están al día.",
    cloud_failed: "Partidas no sincronizadas: {}",
    cloud_anyway: "Pulsa A otra vez para jugar con la partida de esta consola.",
    cloud_offline: "La consola no está conectada.",
    cloud_unreachable: "El servidor no responde ({}).",
    cloud_denied: "El servidor ha rechazado el usuario o el token.",
    cloud_full: "El servidor no acepta más juegos. Los que ya tiene se comparten.",
    cloud_untrusted: "La respuesta no viene de nuestro servidor.",
    cloud_stopped: "Interrumpido.",
    preparing: "Creando la partida guardada. Puede tardar un poco.",
    install_ask: "¿Instalar nds-bootstrap?",
    install_why: "Sirve para iniciar los juegos. Va en la memoria de la consola, sin icono en el menú HOME.",
    install: "Instalar",
    installing: "Instalando. No apagues la consola.",
    install_failed: "No se ha podido instalar nds-bootstrap: {}",
    back: "Atrás",
    quit: "Salir",
    close: "OK",
    launch_failed: "No se ha podido iniciar el juego: {}",
    folder_failed: "No se ha podido abrir la carpeta: {}",
    not_saved: "No se han podido guardar los ajustes: {}",
};

/// The languages the user can choose from.
pub const LANGUAGES: [Language; 5] = [
    Language::English,
    Language::Italian,
    Language::French,
    Language::German,
    Language::Spanish,
];

pub fn of(language: Language) -> &'static Text {
    match language {
        Language::Italian => &ITALIAN,
        Language::French => &FRENCH,
        Language::German => &GERMAN,
        Language::Spanish => &SPANISH,
        Language::English | Language::Japanese => &ENGLISH,
    }
}

/// Puts a value in place of `{}`.
pub fn fill(text: &str, value: impl ToString) -> String {
    text.replacen("{}", &value.to_string(), 1)
}

/// Whether our own font has every character. The font of the console, which has
/// Japanese too, is used otherwise.
pub fn is_in_font(text: &str) -> bool {
    let missing = "¤¦¬\u{AD}±²³µ¹¼½¾";
    text.chars().all(|c| {
        !missing.contains(c)
            && matches!(c, ' '..='~' | '\u{A0}'..='ÿ' | 'œ' | 'Œ' | '–' | '—' | '‘' | '’')
            || matches!(c, '“' | '”' | '„' | '…' | '™' | '€')
    })
}

/// Breaks text between words, so that no line exceeds `max` according to
/// `width`. What does not fit in `lines` is replaced by an ellipsis.
pub fn wrap(text: &str, max: f32, lines: usize, width: impl Fn(&str) -> f32) -> Vec<String> {
    let mut wrapped = vec![String::new()];
    for word in text.split_whitespace() {
        let line = wrapped.last_mut().expect("never empty");
        let longer = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if line.is_empty() || width(&longer) <= max {
            *line = longer;
        } else {
            wrapped.push(word.to_owned());
        }
    }
    let cut = wrapped.len() > lines;
    wrapped.truncate(lines);
    let last = wrapped.len() - 1;
    for (i, line) in wrapped.iter_mut().enumerate() {
        let mut shortened = cut && i == last;
        while !line.is_empty() && width(&with_ellipsis(line, shortened)) > max {
            line.pop();
            shortened = true;
        }
        *line = with_ellipsis(line, shortened);
    }
    wrapped
}

fn with_ellipsis(line: &str, shortened: bool) -> String {
    if shortened {
        format!("{}…", line.trim_end())
    } else {
        line.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translations_are_complete_and_can_be_shown() {
        for language in LANGUAGES {
            for ((name, text), (_, english)) in of(language).all().iter().zip(ENGLISH.all()) {
                let context = format!("{name} in {language:?}");
                assert!(!text.is_empty(), "{context} is empty");
                let values = |t: &str| t.matches("{}").count();
                assert_eq!(values(text), values(english), "{context}");
                assert!(is_in_font(text), "{context}");
            }
        }
        assert!(!is_in_font("日本語") && !is_in_font("½"));
    }

    #[test]
    fn wraps_and_shortens() {
        let wrap = |text, max, lines| wrap(text, max, lines, |t| t.chars().count() as f32);
        assert_eq!(wrap("one two three", 8.0, 3), ["one two", "three"]);
        assert_eq!(wrap("one two three", 8.0, 1), ["one two…"]);
        assert_eq!(wrap("one two three", 7.0, 1), ["one tw…"]);
        assert_eq!(wrap("incomprehensible", 6.0, 2), ["incom…"]);
        assert_eq!(wrap("", 6.0, 2), [""]);
        assert_eq!(fill("{} games", 3), "3 games");
    }
}
