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
    cheats_many, cheats_failed, cheats_choose, cheats_here, cheats_help, cheats_wrong,
    cheats_asking, cheats_server, cheats_updated, cheats_alone, update, tweaks_homebrew, preparing,
    // While L is held
    more, slot_pick, first, last, letter, page_up, sync_never,
    // The save slots of a game
    slots, slot_main, slot_number, slot_new, slot_new_help, slot_empty, slot_there_only, slot_ask,
    slot_name, slot_shared, use_slot, rename, create, slot_delete_ask, slot_delete_all,
    slot_delete_keeps, slot_delete_failed, here, there, today, yesterday, no_date, nothing,
    // Homebrew
    homebrew,
    // Sharing the saves
    cloud, cloud_server, cloud_method, cloud_http, cloud_https, cloud_user, cloud_token,
    cloud_now, cloud_missing, cloud_scan,
    cloud_scan_how, cloud_scan_focus, cloud_scan_wrong, cloud_camera, done,
    cloud_working, cloud_done, cloud_replaced, cloud_same, cloud_failed, cloud_anyway,
    cloud_offline, cloud_unreachable, cloud_denied, cloud_full, cloud_untrusted, cloud_stopped,
    cloud_old_server, cloud_old_app, cloud_certificate, cloud_date,
    // Before a game starts, if its save is another on the server
    checking, sync_ask, sync_sends, sync_replaces, sync_both, sync_gone, synchronize, carry_on,
    slot_gone, sync_game,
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
    save_slot: "Save slot",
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
    cheats_missing: "Cheats come from Conchiglia Cloud, once it is set up, or from a file usrcheat.dat, which you can choose in the settings.",
    cheats_none: "The database has no cheats for this version of the game.",
    cheats_many: "Too many cheats are on. Turn some off to play.",
    cheats_failed: "The cheats could not be read: {}",
    cheats_choose: "Choose the cheat database",
    cheats_here: "Databases in here: {}",
    cheats_help: "A file usrcheat.dat. With \"Auto\" it is looked for in the usual places. Conchiglia Cloud is asked for the games it does not have.",
    cheats_wrong: "This file is not a cheat database.",
    cheats_asking: "Asking the server for the cheats.",
    cheats_server: "The server has no cheat database, or cannot download it. You can upload one on its web page.",
    cheats_updated: "These are the cheats that the server has now.",
    cheats_alone: "Works by itself, without buttons.",
    update: "Update",
    cloud: "Shared saves",
    cloud_server: "Server",
    cloud_method: "Connection",
    cloud_http: "Faster. The saves can be read on the way, but not changed.",
    cloud_https: "Safer, but slower. The saves cannot be read on the way.",
    cloud_user: "User",
    cloud_token: "Token",
    cloud_now: "Synchronize now",
    cloud_missing: "First scan the QR code of your Conchiglia Cloud page, or fill in the server, the user and the token.",
    cloud_scan: "Scan the QR code",
    cloud_scan_how: "Point the outer camera at the QR code on your Conchiglia Cloud page.",
    cloud_scan_focus: "It has to be in focus: about 20 cm away.",
    cloud_scan_wrong: "That is not a code of Conchiglia Cloud.",
    cloud_camera: "The camera does not work ({}).",
    done: "Done",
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
    cloud_untrusted: "What answers at that address is not Conchiglia Cloud.",
    cloud_stopped: "Stopped.",
    cloud_old_server: "The server is too old for this version of Conchiglia. Update Conchiglia Cloud on the server.",
    cloud_old_app: "The server is too new for this version of Conchiglia. Update Conchiglia on this console.",
    cloud_certificate: "The certificate of the server cannot be trusted. Check the address of the server.",
    cloud_date: "The certificate of the server is not valid today. Check the date in the settings of the console.",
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
    more: "More",
    slot_pick: "Choose slot",
    first: "First",
    last: "Last",
    letter: "Letter",
    page_up: "Page up",
    sync_never: "The save of this program cannot be synchronized.",
    slots: "Save slots",
    slot_main: "Main",
    slot_number: "Slot {}",
    slot_new: "New slot",
    slot_new_help: "With a new slot you can start the game over without losing the other saves.",
    slot_empty: "Empty",
    slot_there_only: "Only on the cloud",
    slot_ask: "Which save?",
    slot_name: "Name of the slot",
    slot_shared: "Synchronized",
    use_slot: "Use",
    rename: "Rename",
    create: "Create",
    slot_delete_ask: "Delete this save?",
    slot_delete_all: "It is deleted from the cloud and from your other devices too.",
    slot_delete_keeps: "A copy stays here, as .bak.",
    slot_delete_failed: "The save could not be deleted: {}",
    here: "This console: {}",
    there: "Cloud: {}",
    today: "today",
    yesterday: "yesterday",
    no_date: "unknown date",
    nothing: "nothing",
    checking: "Comparing the save with the cloud.",
    sync_ask: "The save on the cloud is different",
    sync_sends: "Synchronizing sends the one of this console to the cloud.",
    sync_replaces: "Synchronizing puts the one of the cloud on this console.",
    sync_both: "Both have changed. The most recent wins, and a copy of the other is kept.",
    sync_gone: "It was deleted on another device. Synchronizing removes it from here too, and leaves a copy.",
    synchronize: "Synchronize",
    carry_on: "Continue",
    slot_gone: "This save was deleted on another device. Choose another one to play.",
    sync_game: "Synchronize this game",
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
    save_slot: "Slot di salvataggio",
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
    cheats_missing: "I trucchi arrivano da Conchiglia Cloud, se è configurato, o da un file usrcheat.dat, che puoi scegliere nelle impostazioni.",
    cheats_none: "Il database non ha trucchi per questa versione del gioco.",
    cheats_many: "Ci sono troppi trucchi attivi. Disattivane alcuni per giocare.",
    cheats_failed: "Non è stato possibile leggere i trucchi: {}",
    cheats_choose: "Scegli il database dei trucchi",
    cheats_here: "Database qui dentro: {}",
    cheats_help: "Un file usrcheat.dat. Con «Auto» viene cercato nei soliti posti. Per i giochi che non ha, i trucchi si chiedono a Conchiglia Cloud.",
    cheats_wrong: "Questo file non è un database dei trucchi.",
    cheats_asking: "Chiedo i trucchi al server.",
    cheats_server: "Il server non ha un database dei trucchi, o non riesce a scaricarlo. Puoi caricarne uno dalla sua pagina web.",
    cheats_updated: "Questi sono i trucchi che il server ha adesso.",
    cheats_alone: "Funziona da solo, senza pulsanti.",
    update: "Aggiorna",
    cloud: "Salvataggi condivisi",
    cloud_server: "Server",
    cloud_method: "Connessione",
    cloud_http: "Più veloce. Lungo il percorso i salvataggi si possono leggere, ma non modificare.",
    cloud_https: "Più sicuro, ma più lento. Lungo il percorso nessuno può leggere i salvataggi.",
    cloud_user: "Utente",
    cloud_token: "Token",
    cloud_now: "Sincronizza ora",
    cloud_missing: "Prima scansiona il codice QR della tua pagina Conchiglia Cloud, o inserisci server, utente e token.",
    cloud_scan: "Scansiona il codice QR",
    cloud_scan_how: "Inquadra con la fotocamera esterna il codice QR della tua pagina Conchiglia Cloud.",
    cloud_scan_focus: "Deve essere a fuoco: a circa 20 cm.",
    cloud_scan_wrong: "Non è un codice di Conchiglia Cloud.",
    cloud_camera: "La fotocamera non funziona ({}).",
    done: "Fatto",
    cloud_working: "Sincronizzo i salvataggi. Tieni premuto B per fermare.",
    cloud_done: "Salvataggi inviati: {}. Ricevuti: {}.",
    cloud_replaced: "Sostituiti da altri più recenti, e conservati come .bak: {}.",
    cloud_same: "I salvataggi sono aggiornati.",
    cloud_failed: "Salvataggi non sincronizzati: {}",
    cloud_anyway: "Premi di nuovo A per giocare con il salvataggio locale.",
    cloud_offline: "La console non è connessa.",
    cloud_unreachable: "Il server non risponde ({}).",
    cloud_denied: "Il server ha rifiutato l'utente o il token.",
    cloud_full: "Il server non accetta altri giochi. Quelli già presenti sono condivisi.",
    cloud_untrusted: "A quell'indirizzo non risponde Conchiglia Cloud.",
    cloud_stopped: "Interrotto.",
    cloud_old_server: "Il server è troppo vecchio per questa versione di Conchiglia. Aggiorna Conchiglia Cloud sul server.",
    cloud_old_app: "Il server è troppo recente per questa versione di Conchiglia. Aggiorna Conchiglia su questa console.",
    cloud_certificate: "Il certificato del server non è affidabile. Controlla l'indirizzo del server.",
    cloud_date: "Il certificato del server oggi non è valido. Controlla la data nelle impostazioni della console.",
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
    more: "Altro",
    slot_pick: "Scegli slot",
    first: "Primo",
    last: "Ultimo",
    letter: "Lettera",
    page_up: "Pagina su",
    sync_never: "Il salvataggio di questo programma non si può sincronizzare.",
    slots: "Slot di salvataggio",
    slot_main: "Principale",
    slot_number: "Slot {}",
    slot_new: "Nuovo slot",
    slot_new_help: "Con un nuovo slot puoi ricominciare il gioco senza perdere gli altri salvataggi.",
    slot_empty: "Vuoto",
    slot_there_only: "Solo nel cloud",
    slot_ask: "Quale salvataggio?",
    slot_name: "Nome dello slot",
    slot_shared: "Sincronizzato",
    use_slot: "Usa",
    rename: "Rinomina",
    create: "Crea",
    slot_delete_ask: "Eliminare questo salvataggio?",
    slot_delete_all: "Viene eliminato anche dal cloud e dagli altri dispositivi.",
    slot_delete_keeps: "Qui ne resta una copia, come .bak.",
    slot_delete_failed: "Non è stato possibile eliminare il salvataggio: {}",
    here: "Questa console: {}",
    there: "Cloud: {}",
    today: "oggi",
    yesterday: "ieri",
    no_date: "data sconosciuta",
    nothing: "niente",
    checking: "Confronto il salvataggio con il cloud.",
    sync_ask: "Il salvataggio nel cloud è diverso",
    sync_sends: "Sincronizzando invii al cloud quello di questa console.",
    sync_replaces: "Sincronizzando metti su questa console quello del cloud.",
    sync_both: "Sono cambiati entrambi. Vince il più recente, e dell'altro resta una copia.",
    sync_gone: "È stato eliminato su un altro dispositivo. Sincronizzando viene tolto anche da qui, e ne resta una copia.",
    synchronize: "Sincronizza",
    carry_on: "Continua",
    slot_gone: "Questo salvataggio è stato eliminato su un altro dispositivo. Scegline un altro per giocare.",
    sync_game: "Sincronizza questo gioco",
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
    save_slot: "Emplacement",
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
    cheats: "Triche",
    cheats_missing: "Les codes viennent de Conchiglia Cloud, une fois configuré, ou d'un fichier usrcheat.dat, à choisir dans les réglages.",
    cheats_none: "La base n'a pas de codes pour cette version du jeu.",
    cheats_many: "Trop de codes sont activés. Désactivez-en pour jouer.",
    cheats_failed: "Les codes n'ont pas pu être lus : {}",
    cheats_choose: "Choisissez la base de codes",
    cheats_here: "Bases dans ce dossier : {}",
    cheats_help: "Un fichier usrcheat.dat. Avec « Auto », il est cherché aux endroits habituels. Conchiglia Cloud complète pour les jeux qu'il n'a pas.",
    cheats_wrong: "Ce fichier n'est pas une base de codes.",
    cheats_asking: "Demande des codes au serveur.",
    cheats_server: "Le serveur n'a pas de base de codes, ou ne peut pas la télécharger. Vous pouvez en envoyer une depuis sa page web.",
    cheats_updated: "Ce sont les codes que le serveur a maintenant.",
    cheats_alone: "Agit tout seul, sans boutons.",
    update: "Actualiser",
    cloud: "Sauvegardes partagées",
    cloud_server: "Serveur",
    cloud_method: "Connexion",
    cloud_http: "Plus rapide. En chemin, les sauvegardes peuvent être lues, mais pas modifiées.",
    cloud_https: "Plus sûr, mais plus lent. En chemin, personne ne peut lire les sauvegardes.",
    cloud_user: "Utilisateur",
    cloud_token: "Jeton",
    cloud_now: "Synchroniser",
    cloud_missing: "Scannez d'abord le code QR de votre page Conchiglia Cloud, ou indiquez le serveur, l'utilisateur et le jeton.",
    cloud_scan: "Scanner le code QR",
    cloud_scan_how: "Visez avec l'appareil photo extérieur le code QR de votre page Conchiglia Cloud.",
    cloud_scan_focus: "Il doit être net : à environ 20 cm.",
    cloud_scan_wrong: "Ce n'est pas un code de Conchiglia Cloud.",
    cloud_camera: "L'appareil photo ne marche pas ({}).",
    done: "Terminé",
    cloud_working: "Synchronisation des sauvegardes. Maintenez B pour arrêter.",
    cloud_done: "Sauvegardes envoyées : {}. Reçues : {}.",
    cloud_replaced: "Remplacées par de plus récentes, et gardées en .bak : {}.",
    cloud_same: "Les sauvegardes sont à jour.",
    cloud_failed: "Sauvegardes non synchronisées : {}",
    cloud_anyway: "Appuyez encore sur A pour jouer avec la sauvegarde locale.",
    cloud_offline: "La console n'est pas connectée.",
    cloud_unreachable: "Le serveur ne répond pas ({}).",
    cloud_denied: "Le serveur a refusé l'utilisateur ou le jeton.",
    cloud_full: "Le serveur n'accepte plus d'autres jeux. Ceux qui y sont déjà sont partagés.",
    cloud_untrusted: "Ce qui répond à cette adresse n'est pas Conchiglia Cloud.",
    cloud_stopped: "Arrêté.",
    cloud_old_server: "Le serveur est trop ancien pour cette version de Conchiglia. Mettez à jour Conchiglia Cloud sur le serveur.",
    cloud_old_app: "Le serveur est trop récent pour cette version de Conchiglia. Mettez à jour Conchiglia sur cette console.",
    cloud_certificate: "Le certificat du serveur n'est pas fiable. Vérifiez l'adresse du serveur.",
    cloud_date: "Le certificat du serveur n'est pas valable aujourd'hui. Vérifiez la date dans les paramètres de la console.",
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
    more: "Plus",
    slot_pick: "Emplacement",
    first: "Premier",
    last: "Dernier",
    letter: "Lettre",
    page_up: "Page préc.",
    sync_never: "La sauvegarde de ce programme ne peut pas être synchronisée.",
    slots: "Emplacements de sauvegarde",
    slot_main: "Principal",
    slot_number: "Emplacement {}",
    slot_new: "Nouvel emplacement",
    slot_new_help: "Un nouvel emplacement permet de recommencer le jeu sans perdre les autres sauvegardes.",
    slot_empty: "Vide",
    slot_there_only: "Seulement sur le cloud",
    slot_ask: "Quelle sauvegarde ?",
    slot_name: "Nom de l'emplacement",
    slot_shared: "Synchronisée",
    use_slot: "Utiliser",
    rename: "Renommer",
    create: "Créer",
    slot_delete_ask: "Supprimer cette sauvegarde ?",
    slot_delete_all: "Elle est aussi supprimée du cloud et de vos autres appareils.",
    slot_delete_keeps: "Une copie reste ici, en .bak.",
    slot_delete_failed: "La sauvegarde n'a pas pu être supprimée : {}",
    here: "Cette console : {}",
    there: "Cloud : {}",
    today: "aujourd'hui",
    yesterday: "hier",
    no_date: "date inconnue",
    nothing: "rien",
    checking: "Comparaison de la sauvegarde avec le cloud.",
    sync_ask: "La sauvegarde du cloud est différente",
    sync_sends: "Synchroniser envoie celle de cette console au cloud.",
    sync_replaces: "Synchroniser met celle du cloud sur cette console.",
    sync_both: "Les deux ont changé. La plus récente l'emporte, et une copie de l'autre est gardée.",
    sync_gone: "Elle a été supprimée sur un autre appareil. Synchroniser l'enlève aussi d'ici, et laisse une copie.",
    synchronize: "Synchroniser",
    carry_on: "Continuer",
    slot_gone: "Cette sauvegarde a été supprimée sur un autre appareil. Choisissez-en une autre pour jouer.",
    sync_game: "Synchroniser ce jeu",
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
    save_slot: "Speicherplatz",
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
    cheats_missing: "Cheats kommen von Conchiglia Cloud, wenn es eingerichtet ist, oder aus einer Datei usrcheat.dat, die du in den Einstellungen wählst.",
    cheats_none: "Die Datenbank hat keine Cheats für diese Version des Spiels.",
    cheats_many: "Zu viele Cheats sind an. Schalte einige aus, um zu spielen.",
    cheats_failed: "Die Cheats konnten nicht gelesen werden: {}",
    cheats_choose: "Wähle die Cheat-Datenbank",
    cheats_here: "Datenbanken hier: {}",
    cheats_help: "Eine Datei usrcheat.dat. Mit „Auto“ wird sie an den üblichen Orten gesucht. Für Spiele, die ihr fehlen, wird Conchiglia Cloud gefragt.",
    cheats_wrong: "Diese Datei ist keine Cheat-Datenbank.",
    cheats_asking: "Der Server wird nach Cheats gefragt.",
    cheats_server: "Der Server hat keine Cheat-Datenbank oder kann sie nicht laden. Du kannst eine auf seiner Webseite hochladen.",
    cheats_updated: "Das sind die Cheats, die der Server jetzt hat.",
    cheats_alone: "Wirkt von selbst, ohne Tasten.",
    update: "Neu laden",
    cloud: "Geteilte Spielstände",
    cloud_server: "Server",
    cloud_method: "Verbindung",
    cloud_http: "Schneller. Unterwegs können die Spielstände gelesen, aber nicht verändert werden.",
    cloud_https: "Sicherer, aber langsamer. Unterwegs kann niemand die Spielstände lesen.",
    cloud_user: "Benutzer",
    cloud_token: "Token",
    cloud_now: "Jetzt abgleichen",
    cloud_missing: "Scanne zuerst den QR-Code deiner Conchiglia-Cloud-Seite, oder gib Server, Benutzer und Token ein.",
    cloud_scan: "QR-Code scannen",
    cloud_scan_how: "Richte die äußere Kamera auf den QR-Code deiner Conchiglia-Cloud-Seite.",
    cloud_scan_focus: "Er muss scharf sein: etwa 20 cm entfernt.",
    cloud_scan_wrong: "Das ist kein Code von Conchiglia Cloud.",
    cloud_camera: "Die Kamera funktioniert nicht ({}).",
    done: "Fertig",
    cloud_working: "Spielstände werden abgeglichen. Zum Anhalten B gedrückt halten.",
    cloud_done: "Spielstände gesendet: {}. Empfangen: {}.",
    cloud_replaced: "Durch neuere ersetzt und als .bak behalten: {}.",
    cloud_same: "Die Spielstände sind aktuell.",
    cloud_failed: "Spielstände nicht abgeglichen: {}",
    cloud_anyway: "Nochmals A drücken, um mit dem lokalen Stand zu spielen.",
    cloud_offline: "Die Konsole ist nicht verbunden.",
    cloud_unreachable: "Der Server antwortet nicht ({}).",
    cloud_denied: "Der Server hat Benutzer oder Token abgelehnt.",
    cloud_full: "Der Server nimmt keine weiteren Spiele an. Die vorhandenen werden geteilt.",
    cloud_untrusted: "Unter dieser Adresse antwortet nicht Conchiglia Cloud.",
    cloud_stopped: "Angehalten.",
    cloud_old_server: "Der Server ist zu alt für diese Version von Conchiglia. Aktualisiere Conchiglia Cloud auf dem Server.",
    cloud_old_app: "Der Server ist zu neu für diese Version von Conchiglia. Aktualisiere Conchiglia auf dieser Konsole.",
    cloud_certificate: "Dem Zertifikat des Servers kann nicht vertraut werden. Prüfe die Adresse des Servers.",
    cloud_date: "Das Zertifikat des Servers ist heute nicht gültig. Prüfe das Datum in den Einstellungen der Konsole.",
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
    more: "Mehr",
    slot_pick: "Platz wählen",
    first: "Anfang",
    last: "Ende",
    letter: "Buchstabe",
    page_up: "Seite hoch",
    sync_never: "Der Spielstand dieses Programms kann nicht abgeglichen werden.",
    slots: "Speicherplätze",
    slot_main: "Haupt-Spielstand",
    slot_number: "Platz {}",
    slot_new: "Neuer Platz",
    slot_new_help: "Auf einem neuen Platz kannst du das Spiel neu beginnen, ohne die anderen Spielstände zu verlieren.",
    slot_empty: "Leer",
    slot_there_only: "Nur in der Cloud",
    slot_ask: "Welcher Spielstand?",
    slot_name: "Name des Platzes",
    slot_shared: "Abgeglichen",
    use_slot: "Benutzen",
    rename: "Umbenennen",
    create: "Anlegen",
    slot_delete_ask: "Diesen Spielstand löschen?",
    slot_delete_all: "Er wird auch in der Cloud und auf deinen anderen Geräten gelöscht.",
    slot_delete_keeps: "Hier bleibt eine Kopie als .bak.",
    slot_delete_failed: "Der Spielstand konnte nicht gelöscht werden: {}",
    here: "Diese Konsole: {}",
    there: "Cloud: {}",
    today: "heute",
    yesterday: "gestern",
    no_date: "Datum unbekannt",
    nothing: "nichts",
    checking: "Der Spielstand wird mit der Cloud verglichen.",
    sync_ask: "In der Cloud ist ein anderer Spielstand",
    sync_sends: "Abgleichen schickt den dieser Konsole in die Cloud.",
    sync_replaces: "Abgleichen holt den aus der Cloud auf diese Konsole.",
    sync_both: "Beide haben sich geändert. Der neuere gewinnt, vom anderen bleibt eine Kopie.",
    sync_gone: "Er wurde auf einem anderen Gerät gelöscht. Abgleichen entfernt ihn auch hier und behält eine Kopie.",
    synchronize: "Abgleichen",
    carry_on: "Weiter",
    slot_gone: "Dieser Spielstand wurde auf einem anderen Gerät gelöscht. Wähle einen anderen, um zu spielen.",
    sync_game: "Dieses Spiel abgleichen",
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
    save_slot: "Ranura de guardado",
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
    cheats_missing: "Los trucos vienen de Conchiglia Cloud, si está configurado, o de un archivo usrcheat.dat, que puedes elegir en los ajustes.",
    cheats_none: "La base de datos no tiene trucos para esta versión del juego.",
    cheats_many: "Hay demasiados trucos activos. Desactiva algunos para jugar.",
    cheats_failed: "No se han podido leer los trucos: {}",
    cheats_choose: "Elige la base de datos de trucos",
    cheats_here: "Bases de datos aquí: {}",
    cheats_help: "Un archivo usrcheat.dat. Con «Auto» se busca en los sitios habituales. Para los juegos que no tiene, se pregunta a Conchiglia Cloud.",
    cheats_wrong: "Este archivo no es una base de datos de trucos.",
    cheats_asking: "Pidiendo los trucos al servidor.",
    cheats_server: "El servidor no tiene una base de datos de trucos, o no puede descargarla. Puedes subir una en su página web.",
    cheats_updated: "Estos son los trucos que el servidor tiene ahora.",
    cheats_alone: "Actúa solo, sin botones.",
    update: "Actualizar",
    cloud: "Partidas compartidas",
    cloud_server: "Servidor",
    cloud_method: "Conexión",
    cloud_http: "Más rápido. Por el camino las partidas se pueden leer, pero no modificar.",
    cloud_https: "Más seguro, pero más lento. Por el camino nadie puede leer las partidas.",
    cloud_user: "Usuario",
    cloud_token: "Token",
    cloud_now: "Sincronizar ahora",
    cloud_missing: "Primero escanea el código QR de tu página de Conchiglia Cloud, o indica el servidor, el usuario y el token.",
    cloud_scan: "Escanear el código QR",
    cloud_scan_how: "Apunta con la cámara exterior al código QR de tu página de Conchiglia Cloud.",
    cloud_scan_focus: "Tiene que estar enfocado: a unos 20 cm.",
    cloud_scan_wrong: "No es un código de Conchiglia Cloud.",
    cloud_camera: "La cámara no funciona ({}).",
    done: "Listo",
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
    cloud_untrusted: "Lo que responde en esa dirección no es Conchiglia Cloud.",
    cloud_stopped: "Interrumpido.",
    cloud_old_server: "El servidor es demasiado antiguo para esta versión de Conchiglia. Actualiza Conchiglia Cloud en el servidor.",
    cloud_old_app: "El servidor es demasiado nuevo para esta versión de Conchiglia. Actualiza Conchiglia en esta consola.",
    cloud_certificate: "El certificado del servidor no es de confianza. Comprueba la dirección del servidor.",
    cloud_date: "El certificado del servidor no es válido hoy. Comprueba la fecha en los ajustes de la consola.",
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
    more: "Más",
    slot_pick: "Elegir ranura",
    first: "Primero",
    last: "Último",
    letter: "Letra",
    page_up: "Pág. ant.",
    sync_never: "La partida de este programa no se puede sincronizar.",
    slots: "Ranuras de guardado",
    slot_main: "Principal",
    slot_number: "Ranura {}",
    slot_new: "Nueva ranura",
    slot_new_help: "Con una nueva ranura puedes empezar el juego de nuevo sin perder las otras partidas.",
    slot_empty: "Vacía",
    slot_there_only: "Solo en la nube",
    slot_ask: "¿Qué partida?",
    slot_name: "Nombre de la ranura",
    slot_shared: "Sincronizada",
    use_slot: "Usar",
    rename: "Renombrar",
    create: "Crear",
    slot_delete_ask: "¿Eliminar esta partida?",
    slot_delete_all: "También se elimina de la nube y de tus otros dispositivos.",
    slot_delete_keeps: "Aquí queda una copia, como .bak.",
    slot_delete_failed: "No se ha podido eliminar la partida: {}",
    here: "Esta consola: {}",
    there: "Nube: {}",
    today: "hoy",
    yesterday: "ayer",
    no_date: "fecha desconocida",
    nothing: "nada",
    checking: "Comparando la partida con la nube.",
    sync_ask: "La partida de la nube es diferente",
    sync_sends: "Al sincronizar se envía a la nube la de esta consola.",
    sync_replaces: "Al sincronizar se pone en esta consola la de la nube.",
    sync_both: "Las dos han cambiado. Gana la más reciente, y queda una copia de la otra.",
    sync_gone: "Se eliminó en otro dispositivo. Al sincronizar se quita también de aquí, y queda una copia.",
    synchronize: "Sincronizar",
    carry_on: "Continuar",
    slot_gone: "Esta partida se eliminó en otro dispositivo. Elige otra para jugar.",
    sync_game: "Sincronizar este juego",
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

/// When something happened, for the user. Both times are by the clock of the console, which
/// shows the local one.
pub fn date(language: Language, seconds: u64, now: u64) -> String {
    const DAY: u64 = 24 * 60 * 60;
    let text = of(language);
    // Before there was a DS, so it cannot be right.
    if seconds < 365 * DAY {
        return text.no_date.to_owned();
    }
    let time = format!("{:02}:{:02}", seconds / 3600 % 24, seconds / 60 % 60);
    let (then, today) = (seconds / DAY, now / DAY);
    let (year, month, day) = calendar(then);
    let is_this_year = calendar(today).0 == year;
    // Not everyone who reads English puts the day first.
    let name = MONTHS[month as usize - 1];
    let day = match (today.checked_sub(then), language) {
        (Some(0), _) => text.today.to_owned(),
        (Some(1), _) => text.yesterday.to_owned(),
        // Nobody needs the time after so long.
        (_, Language::English | Language::Japanese) if !is_this_year => {
            return format!("{day} {name} {year}");
        }
        (_, Language::German) if !is_this_year => {
            return format!("{day:02}.{month:02}.{year}");
        }
        _ if !is_this_year => return format!("{day:02}/{month:02}/{year}"),
        (_, Language::English | Language::Japanese) => format!("{day} {name}"),
        (_, Language::German) => format!("{day:02}.{month:02}."),
        _ => format!("{day:02}/{month:02}"),
    };
    format!("{day} {time}")
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The year, month and day that are so many days after the first of 1970.
fn calendar(days: u64) -> (u64, u64, u64) {
    // Counted from a first of March, so that the day that is not always there comes last.
    let days = days + 719_468;
    let (era, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let is_next = month >= 10;
    let month = if is_next { month - 9 } else { month + 3 };
    (era * 400 + year + u64::from(is_next), month, day)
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

/// Breaks text anywhere, for what has no words.
pub fn fold(text: &str, max: f32, width: impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines = vec![String::new()];
    for c in text.chars() {
        let line = lines.last_mut().expect("never empty");
        line.push(c);
        if width(line) > max && line.chars().count() > 1 {
            line.pop();
            lines.push(c.to_string());
        }
    }
    lines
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
    fn tells_when_it_was() {
        let days = [0, 58, 59, 11_016, 11_017, 20_811, 47_540];
        let dates = [
            (1970, 1, 1),
            (1970, 2, 28),
            (1970, 3, 1),
            (2000, 2, 29),
            (2000, 3, 1),
            (2026, 12, 24),
            (2100, 2, 28),
        ];
        assert_eq!(days.map(calendar), dates);
        let now = 20_811 * 86_400 + 60;
        let shown = |ago| date(Language::Italian, now - ago, now);
        assert_eq!(shown(0), "oggi 00:01");
        assert_eq!(shown(61), "ieri 23:59");
        assert_eq!(shown(86_400 * 2), "22/12 00:01");
        assert_eq!(shown(86_400 * 360), "29/12/2025");
        let shown = |language, ago| date(language, now - ago, now);
        assert_eq!(shown(Language::German, 86_400 * 2), "22.12. 00:01");
        assert_eq!(shown(Language::English, 86_400 * 2), "22 Dec 00:01");
        assert_eq!(shown(Language::English, 86_400 * 360), "29 Dec 2025");
        assert_eq!(date(Language::English, 0, now), "unknown date");
        // The clock may have been put back.
        assert_eq!(date(Language::French, now + 86_400, now), "25/12 00:01");
    }

    #[test]
    fn wraps_and_shortens() {
        let wrap = |text, max, lines| wrap(text, max, lines, |t| t.chars().count() as f32);
        assert_eq!(wrap("one two three", 8.0, 3), ["one two", "three"]);
        assert_eq!(wrap("one two three", 8.0, 1), ["one two…"]);
        assert_eq!(wrap("one two three", 7.0, 1), ["one tw…"]);
        assert_eq!(wrap("incomprehensible", 6.0, 2), ["incom…"]);
        assert_eq!(wrap("", 6.0, 2), [""]);
        let fold = |text, max| fold(text, max, |t| t.chars().count() as f32);
        assert_eq!(fold("a token", 3.0), ["a t", "oke", "n"]);
        assert_eq!(fold("", 3.0), [""]);
        assert_eq!(fold("ab", 0.5), ["a", "b"]);
        assert_eq!(fill("{} games", 3), "3 games");
    }
}
