
## Settings: the model and state layers (defaults, storage, network, about, shortcuts, skills, open at login, keys)

# Defaults for new Tasks, line at the top of the pane. `concierge chat` is a command; keep it in backticks.
settings-m-defaults-applies-to = Vale per le nuove attività avviate dalla finestra principale, dal pannello rapido e da `concierge chat`. Le automazioni mantengono le proprie impostazioni.

# Defaults for new Tasks, note under the "Follow my last choice" switch.
settings-m-defaults-follow-note = Se cambi il livello di accesso o la modalità di approvazione di un’attività, la nuova impostazione vale anche per le attività future.

# Note after a change switched Grants off. { $name } is a Grant such as Browser control, { $level } the Access level.
settings-m-defaults-off-one = { $name } è ora disattivato perché { $level } non lo consente.

# Same for several Grants. { $names } is a list of Grants.
settings-m-defaults-off-many = { $names } sono ora disattivati perché { $level } non li consente.

# Confirm dialog title before every new Task starts at Full access.
settings-m-defaults-full-title = Avviare tutte le nuove attività con accesso completo?

# Confirm dialog text for Full access.
settings-m-defaults-full-detail = Le nuove attività agiranno per tuo conto, senza isolamento.

# Confirm button for Full access.
settings-m-defaults-full-confirm = Usa accesso completo

# Confirm dialog title before every new Task starts in Never ask mode.
settings-m-defaults-never-ask-title = Avviare tutte le nuove attività con «Non chiedere mai»?

# Confirm dialog title before every new Task starts in Auto mode.
settings-m-defaults-auto-title = Avviare tutte le nuove attività in modalità automatica?

# Confirm dialog text for Auto mode.
settings-m-defaults-auto-detail = Le nuove attività procederanno senza chiedere conferma per tutto ciò che il loro livello di accesso consente.

# Confirm button for Auto mode.
settings-m-defaults-auto-confirm = Usa modalità automatica

# Confirm dialog title before a Grant is on for every new Task. { $grant } is the Grant's name.
settings-m-defaults-grant-title = Avviare tutte le nuove attività con { $grant }?

# Confirm dialog text for the browser control Grant.
settings-m-defaults-grant-detail-browser = Le nuove attività potranno usare il tuo browser con le sessioni già aperte.

# Confirm dialog text for the computer use Grant.
settings-m-defaults-grant-detail-computer = Le nuove attività potranno vedere lo schermo e controllare mouse e tastiera, se glielo consenti a ogni turno.

# Confirm button for a Grant. { $grant } is the Grant's name.
settings-m-defaults-grant-confirm = Attiva { $grant }

# Access level row note. { $note } is what the level allows, { $names } the Grants it switches off.
settings-m-defaults-level-switches-off = { $note } Disattiva { $names }.

# Approval mode row note for Ask.
settings-m-defaults-mode-ask = Chiede conferma per ogni scrittura, comando shell e azione verso l’esterno.

# Approval mode row note for Auto.
settings-m-defaults-mode-auto = Procede in autonomia e chiede conferma prima di eliminare definitivamente file fuori dalle bozze dell’attività.

# Approval mode row note for Never ask. Ask first is a Connector setting.
settings-m-defaults-mode-never-ask = Procede senza chiedere conferma, salvo per i connettori impostati su «Chiedi prima».

# Model and thinking level lists, first row: Claude Code's own default.
settings-m-defaults-claude-code-default = Predefinito di Claude Code

# Model list, shown while Claude Code has not said which models it offers.
settings-m-defaults-models-unknown = I modelli compaiono dopo l’avvio di Claude.

# Model list, line under the first row when Claude Code gives no description.
settings-m-defaults-whichever-model = Il modello scelto da Claude Code.

# Model list, line under the first row when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-in-use-until = In uso finché Claude Code non offre di nuovo { $name }.

# Model list, warning when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-no-longer-offered = Claude Code non offre più { $name }. Le nuove attività usano il suo modello predefinito.

# Model name with the 1M token context suffix. { $name } is the model alias, such as Sonnet.
settings-m-defaults-wide-context = { $name } (contesto da 1 M)

# Thinking level row, line under Claude Code default.
settings-m-defaults-think-default-detail = Claude Code decide quanto ragionare.

# Thinking level row name.
settings-m-defaults-think-low = Basso

# Thinking level row, line under Low.
settings-m-defaults-think-low-detail = Il più rapido

# Thinking level row name.
settings-m-defaults-think-medium = Medio

# Thinking level row, line under Medium.
settings-m-defaults-think-medium-detail = Equilibrato

# Thinking level row name.
settings-m-defaults-think-high = Alto

# Thinking level row, line under High.
settings-m-defaults-think-high-detail = Più approfondito

# Thinking level row name.
settings-m-defaults-think-xhigh = Molto alto

# Thinking level row, line under Extra high.
settings-m-defaults-think-xhigh-detail = Ancora più approfondito

# Thinking level row name.
settings-m-defaults-think-max = Massimo

# Thinking level row, line under Max.
settings-m-defaults-think-max-detail = Il più approfondito

# Storage settings, line at the top of the pane.
settings-m-storage-intro = Le attività e tutto ciò che Concierge e le sue attività conservano su questo computer, comprese le attività eliminate. I file rimossi da qui finiscono nel cestino.

# Storage settings, line under the "Clean up deleted Tasks" button: what it takes and what it leaves.
settings-m-storage-cleanup-line = Le bozze e i file di sessione dei loro agenti. I file creati nelle tue cartelle o nella cartella personale rimangono. Rimuovili uno per uno in «Attività».

# Storage settings, line above the list of Tasks.
settings-m-storage-tasks-line = Tutte le attività attive e quelle eliminate che hanno ancora file sul disco, con i dati che conservano. Selezionane più di una per eliminarle insieme.

# Storage settings, line above the orphans: files that belong to no Task.
settings-m-storage-orphans-line = Cartelle delle bozze e file di Claude Code che non appartengono ad attività note a Concierge.

# Storage settings, note under the speech model row: what removing it costs.
settings-m-storage-speech-model-note = La dettatura scaricherà di nuovo il modello necessario al prossimo utilizzo.

# Storage settings, tooltip on a disabled Move to trash button for a live Task's Scratch or Claude Code files.
settings-m-storage-in-use = L’attività lo usa ancora. Elimina l’attività per rimuoverlo.

# Storage settings, tooltip on a disabled Move to trash button for an Output outside the cleanable folders.
settings-m-storage-outside = Si trova fuori dalle cartelle che Concierge può ripulire.

# Storage settings, title for a Task that has no title yet.
settings-m-storage-untitled = Senza titolo

# Storage settings, filter choice: all Tasks, live and deleted.
settings-m-storage-shown-all = Tutte

# Storage settings, filter choice: only Tasks that were not deleted.
settings-m-storage-shown-live = Attive

# Storage settings, filter choice: only deleted Tasks.
settings-m-storage-shown-deleted = Eliminate

# Storage settings, sort choice: largest first.
settings-m-storage-sort-size = Dimensione

# Storage settings, sort choice: latest first.
settings-m-storage-sort-date = Data

# Storage settings, Project filter choice for a Project without a name.
settings-m-storage-unnamed-project = Progetto senza nome

# Storage settings, Project filter choice for Tasks in no Project.
settings-m-storage-no-project = Nessun progetto

# Storage settings, Project filter button when no Project is picked.
settings-m-storage-all-projects = Tutti i progetti

# Dialog title before a deleted Task is removed from the Sync server. { $title } is the Task's title.
settings-m-storage-remove-title = Rimuovere «{ $title }» dal server?

# Dialog text under that title. { $server } is the Sync server's host.
settings-m-storage-remove-note = Cronologia, file e copie pubblicate verranno eliminati definitivamente da { $server }. Ogni macchina che ne ha una copia, comprese quelle dei collaboratori, la rimuoverà alla prossima sincronizzazione. Fino ad allora la copia locale resta disponibile. L’operazione è irreversibile.

# Task title used inside the remove-from-server question when the Task has no title.
settings-m-storage-untitled-task = Attività senza titolo

# Line under a Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-active = Attiva { $when }

# Line under a deleted Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-deleted = Eliminata { $when }

# Storage totals bar legend: Task Scratch folders.
settings-m-storage-share-scratch = Bozze

# Storage totals bar legend: files attached to messages.
settings-m-storage-share-attachments = Allegati

# Storage totals bar legend: Outputs kept outside a Scratch folder.
settings-m-storage-share-outputs-elsewhere = Output fuori dalle bozze

# Storage totals bar legend: Claude Code session files.
settings-m-storage-share-claude-sessions = Sessioni Claude Code

# Storage totals bar legend: Codex session files.
settings-m-storage-share-codex-sessions = Sessioni Codex

# Storage totals bar legend: Pi session files.
settings-m-storage-share-pi-sessions = Sessioni Pi

# Storage totals bar legend: Muse Code session files.
settings-m-storage-share-muse-sessions = Sessioni Muse Code

# Storage totals bar legend: downloaded speech models.
settings-m-storage-share-speech-models = Modelli vocali

# Storage totals bar legend: Concierge's database.
# Same as English.
settings-m-storage-share-database = Database

# Storage item kind label: a Scratch folder.
settings-m-storage-kind-scratch = Bozze

# Storage item kind label: an Output the Task created.
settings-m-storage-kind-created = Creato

# Storage item kind label: an Output the Task changed.
settings-m-storage-kind-changed = Modificato

# Storage item kind label: a folder the Task works in.
settings-m-storage-kind-work-folder = Cartella di lavoro

# Storage item kind label: the downloaded speech model.
settings-m-storage-kind-speech-model = Modelli vocali

# Storage item line when the file is gone.
settings-m-storage-missing = Mancante

# Storage item line. { $size } is a size such as 2.1 MB.
settings-m-storage-in-attachments = { $size } di allegati

# Storage item line for an Output or work folder inside the Task's Scratch.
settings-m-storage-in-scratch = Nelle bozze

# Summary of files a bulk action moves to the trash, such as "3 items, 2.1 MB".
settings-m-storage-batch-summary = { $count ->
    [one] { $count } elemento, { $size }
   *[other] { $count } elementi, { $size }
}

# Count of files, such as "3 items".
settings-m-storage-items = { $count ->
    [one] { $count } elemento
   *[other] { $count } elementi
}

# Message after files were moved to the trash. { $size } is the space freed.
settings-m-storage-trashed = { $count ->
    [one] { $count } elemento ({ $size }) spostato nel cestino.
   *[other] { $count } elementi ({ $size }) spostati nel cestino.
}

# Storage settings, tooltip on a deleted Task that can't be picked for bulk cleanup.
settings-m-storage-nothing-to-clean = Restano solo i file nelle tue cartelle o nella cartella personale. Rimuovili uno per uno.

settings-m-storage-hidden-tasks = { $count ->
    [one] { $count } attività eliminata senza più nulla su disco è nascosta.
   *[other] { $count } attività eliminate senza più nulla su disco sono nascoste.
}

# Storage settings, bulk summary under the list. "Tasks" are Concierge Tasks.
settings-m-storage-bulk-summary = { $count ->
    [one] { $count } attività, { $size }
   *[other] { $count } attività, { $size }
}

# Dialog title before deleting one picked Task. { $title } is the Task's title.
settings-m-storage-bulk-delete-one = Eliminare «{ $title }»?

# Dialog title before deleting several picked Tasks.
settings-m-storage-bulk-delete-many = { $count ->
    [one] Eliminare { $count } attività?
   *[other] Eliminare { $count } attività?
}

# Dialog text when the one picked Task was deleted already. { $size } is the space its files take.
settings-m-storage-bulk-description-already-one = L’attività è già stata eliminata. Le bozze e i file di sessione ({ $size }) verranno spostati nel cestino. I file creati nelle tue cartelle o nella cartella personale rimarranno.

# Dialog text when every picked Task was deleted already.
settings-m-storage-bulk-description-already-many = Le attività sono già state eliminate. Le bozze e i file di sessione ({ $size }) verranno spostati nel cestino. I file creati nelle tue cartelle o nella cartella personale rimarranno.

# Dialog text when the one picked Task is live.
settings-m-storage-bulk-description-live-one = La conversazione verrà eliminata. Le bozze e i file di sessione ({ $size }) verranno spostati nel cestino. I file creati nelle tue cartelle o nella cartella personale rimarranno.

# Dialog text when several live Tasks are picked.
settings-m-storage-bulk-description-live-many = Le conversazioni verranno eliminate. Le bozze e i file di sessione ({ $size }) verranno spostati nel cestino. I file creati nelle tue cartelle o nella cartella personale rimarranno.

# Dialog text when live Tasks are picked together with exactly one that was deleted already.
settings-m-storage-bulk-description-mixed-one = Le conversazioni verranno eliminate. Le bozze e i file di sessione ({ $size }) verranno spostati nel cestino. Un’attività era già stata eliminata e ne restano solo i file. I file creati nelle tue cartelle o nella cartella personale rimarranno.

# Dialog text when live Tasks are picked together with { $already } that were deleted already (two or more).
settings-m-storage-bulk-description-mixed-many = Le conversazioni verranno eliminate. Le bozze e i file di sessione ({ $size }) verranno spostati nel cestino. { $already } attività erano già state eliminate e ne restano solo i file. I file creati nelle tue cartelle o nella cartella personale rimarranno.

# Storage settings, row over the list while nothing is picked.
settings-m-storage-select-all = Seleziona tutto

# Storage settings, row over the list. { $picked } of { $selectable } Tasks are picked and take { $size }.
settings-m-storage-selection-line = { $picked } di { $selectable } selezionate · { $size }

# Message after Tasks were deleted from the Storage list.
settings-m-storage-bulk-deleted = { $count ->
    [one] { $count } attività eliminata.
   *[other] { $count } attività eliminate.
}

# Error when the one live Task could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-one = Impossibile eliminare l’attività. ({ $error })

# Error when some of several live Tasks could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-many = Impossibile eliminare { $failed } attività su { $asked }. ({ $error })

# Delete Task dialog text when the Task's storage was not read yet.
settings-m-storage-deletion-general = La conversazione verrà eliminata. Le bozze e i file di sessione verranno spostati nel cestino. I file modificati nelle tue cartelle rimarranno.

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-scratch = le bozze ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-claude = la sessione Claude Code ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-codex = la sessione Codex ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-pi = la sessione Pi ({ $size })

# Part of the delete question: the Muse Code session. { $size } is its size, such as 48 KB.
settings-m-storage-deletion-muse = la sessione Muse Code ({ $size })

# Delete Task dialog text when no files go to the trash.
settings-m-storage-deletion-nothing = La conversazione verrà eliminata.

# Delete Task dialog text when one thing goes to the trash. { $what } is such as "its Scratch (2.1 MB)".
settings-m-storage-deletion-one = La conversazione verrà eliminata. Nel cestino: { $what }.

# Delete Task dialog text when two things go to the trash.
settings-m-storage-deletion-two = La conversazione verrà eliminata. Nel cestino: { $first } e { $second }.

# Delete Task dialog, added after the text above when the Task created Outputs outside its Scratch.
settings-m-storage-deletion-with-outputs = { $moved } L’attività ha creato anche i file qui sotto. Rimarranno se non li selezioni.

# Network settings, line at the top of the pane: what the lists are for and when a change takes hold.
settings-m-network-applies-to = Vale per ogni attività ed esecuzione al di sotto dell’accesso alla cartella personale, al prossimo avvio dell’agente. Gli agenti già in esecuzione conservano gli host iniziali.

# Network settings note on what no list can do. `:28981` is a port.
settings-m-network-ports-note = Al di sotto dell’accesso alla cartella personale, le attività raggiungono solo le porte 80 e 443. Per altre porte, ad esempio Paperless su `:28981`, usa l’accesso alla cartella personale.

# Network settings note on why a host on this computer can stay blocked after it was added.
settings-m-network-localhost-note = Un nome che punta solo a questo computer rimane bloccato anche se è in elenco, a meno che l’elenco includa anche `localhost` o il suo indirizzo.

# Network settings line above the user's own hosts. Folder access and Sandboxed are access levels.
settings-m-network-your-hosts-line = Questi host sono raggiungibili con l’accesso alla cartella. In sandbox sono disponibili solo gli host necessari all’harness.

# Network settings line above a Connector's hosts. Home access, Sandboxed are access levels.
settings-m-network-servers-line = Ogni connettore raggiunge i propri host anche in sandbox e negli altri livelli al di sotto dell’accesso alla cartella personale.

# Network settings line above the built-in hosts.
settings-m-network-built-in-line = Questi host sono già disponibili per ogni attività.

# Network settings line above the hosts a Task's proxy refused.
settings-m-network-refused-line = Aggiungi un host per renderlo raggiungibile con l’accesso alla cartella. I tentativi di raggiungere gli host in elenco sono stati bloccati.

# Alert note when the network settings file is invalid; what is wrong with the file shows under it.
settings-m-network-problem-note = Le attività con un livello inferiore all’accesso completo possono avviarsi solo dopo la correzione del file delle impostazioni di rete. Aprilo, correggi il problema qui sotto e riprova.

# Placeholder of the host field while it is empty.
# Same as English.
settings-m-network-placeholder = example.com

# Refusal under the host field when the host is already listed. { $host } is the typed host.
settings-m-network-already-in-list = `{ $host }` è già in elenco.

# Refusal under the host field when a listed pattern covers the typed host.
settings-m-network-list-covers = La voce `{ $listed }` in elenco include già `{ $host }`.

settings-m-network-invalid = `{ $host }` non è un nome host, un carattere jolly `*.` o un indirizzo IP.
settings-m-network-apex = Copre i sottodomini di { $apex }, non { $apex } stesso. Aggiungi { $apex } a parte se ti serve anche quello.
settings-m-network-shared-service = { $service } ospita siti di chiunque, quindi *.{ $service } consente alle attività di raggiungerli tutti, compresi quelli di sconosciuti. Indica invece l’host esatto.
settings-m-network-top-level = *.{ $domain } copre tutti i siti sotto .{ $domain }. Indica invece gli host che ti servono.

# Refusal under the host field when a built-in host is reached at every access level.
settings-m-network-reached-every-level = `{ $host }` è già raggiungibile a ogni livello.

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-every-level-through = `{ $host }` è già raggiungibile a ogni livello tramite `{ $through }`.

# Refusal under the host field when a built-in host is reached by Folder access.
settings-m-network-reached-folder-access = `{ $host }` è già raggiungibile con l’accesso alla cartella.

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-folder-access-through = `{ $host }` è già raggiungibile con l’accesso alla cartella tramite `{ $through }`.

# About, and the copied version info: the build of a development build.
settings-m-about-development-build = Build di sviluppo

# About, "Installed" row: the app was built from source, not installed as an AppImage or from Nix.
settings-m-about-install-mac-app = App per Mac
settings-m-about-install-source = Compilata dal sorgente

# Copied version info line. { $build } is a commit and date, or the development build text.
# Same as English.
settings-m-about-build-line = Build: { $build }

# Copied version info line. { $install } is AppImage, Nix or the built-from-source text.
settings-m-about-installed-line = Installazione: { $install }

# Copied version info line. { $id } is the app id, such as dev.ensemblr.concierge.
settings-m-about-app-id-line = ID app: { $id }

# Copied version info line. { $version } is the daemon's version.
settings-m-about-service-line = Servizio in background: { $version }

# Row label in the report's App section.
settings-m-about-row-version = Versione

# Row label in the report's App section.
# Same as English.
settings-m-about-row-build = Build

# Row label in the report's App section.
settings-m-about-row-installed = Installazione

# Row label in the report's App section.
settings-m-about-row-app-id = ID app

# Shortcuts settings, command name: start a new chat.
settings-m-shortcuts-label-new-chat = Nuova chat

# Shortcuts settings, command name: open Settings.
settings-m-shortcuts-label-open-settings = Apri impostazioni

# Shortcuts settings, command name: search across all Tasks.
settings-m-shortcuts-label-search-tasks = Cerca in tutte le attività

# Shortcuts settings, command name: go to the previous Task in the sidebar.
settings-m-shortcuts-label-previous-task = Attività precedente

# Shortcuts settings, command name: go to the next Task in the sidebar.
settings-m-shortcuts-label-next-task = Attività successiva

# Shortcuts settings, command name: scroll to the message the user wrote before.
settings-m-shortcuts-label-previous-prompt = Prompt precedente

# Shortcuts settings, command name: scroll to the message the user wrote after.
settings-m-shortcuts-label-next-prompt = Prompt successivo

# Shortcuts settings, command name: toggle the sidebar.
settings-m-shortcuts-label-toggle-sidebar = Mostra o nascondi la barra laterale

# Shortcuts settings, command name: toggle the Outputs panel.
settings-m-shortcuts-label-toggle-outputs = Mostra o nascondi gli output

# Shortcuts settings, command name on macOS: the app stays in the menu bar, so this closes windows only.
settings-m-shortcuts-label-close-all-windows = Chiudi tutte le finestre

# Shortcuts settings, command name on Linux: quit the app.
settings-m-shortcuts-label-quit = Esci

# Shortcuts settings, line under the search command.
settings-m-shortcuts-description-search-tasks = Porta il cursore nel campo di ricerca della barra laterale.

# Shortcuts settings, line under the previous and next prompt commands.
settings-m-shortcuts-description-prompt-jump = Scorre l’attività aperta al messaggio che hai scritto prima o dopo.

# Shortcuts settings, line under the close-all-windows command on macOS.
settings-m-shortcuts-description-quit-mac = Concierge continua a funzionare nella barra dei menu. Per uscire, usa il menu dell’icona.

# Shortcuts settings, line under the quit command on Linux.
settings-m-shortcuts-description-quit = Funziona da ogni finestra di Concierge.

# Shortcuts settings, warning under a command whose keystroke another command has. { $command } is that command's name.
settings-m-shortcuts-clash-command = È anche la scorciatoia di { $command }

# Shortcuts settings, warning under a command whose keystroke text fields act on.
settings-m-shortcuts-clash-text-fields = I campi di testo usano questo tasto

# Send key setting, detail under the Enter option on Linux.
settings-m-shortcuts-detail-enter-linux = Shift+Enter inserisce una nuova riga.

# Send key setting, detail under the Enter option on macOS. ⇧ is the Shift key glyph.
settings-m-shortcuts-detail-enter-mac = ⇧Enter inserisce una nuova riga.

# Send key setting, detail under the Ctrl+Enter (⌘Enter on macOS) option.
settings-m-shortcuts-detail-ctrl-enter = Invio inserisce una nuova riga.

# Composer hint. { $keys } is the key that sends, such as Enter or Ctrl+Enter.
settings-m-shortcuts-hint-send = { $keys } per inviare

# Quick panel hint under an answer. { $keys } is the key that sends.
settings-m-shortcuts-hint-quick-panel = { $keys } invia la domanda · Esc chiude

# Skills section, text under the section title. Scratch is a Task's own folder.
settings-m-skills-intro = Le competenze sono istruzioni che tutti gli agenti caricano quando sono pertinenti. Si sincronizzano con le altre macchine. Al di sotto dell’accesso completo, le attività salvano le nuove competenze nelle bozze perché tu possa aggiungerle.

# Skills section, line under the Concierge Skills title.
settings-m-skills-concierge-line = Le nuove attività ricevono le competenze attive oltre a quelle del proprio agente.

# Skills section, shown when the list of Concierge Skills is empty.
settings-m-skills-none-yet = Nessuna competenza di Concierge. Aggiungine una per renderla disponibile a tutti gli agenti.

# Skills section, line under the agents' own skills title.
settings-m-skills-harnesses-line = Le gestiscono gli agenti. Concierge le elenca soltanto. Per aggiungerle o rimuoverle, usa l’agente.

# Skills section, shown when an agent's list holds none.
settings-m-skills-no-own = Nessuna competenza propria.

# Delete dialog title. { $name } is the Skill's name.
settings-m-skills-delete-title = Eliminare «{ $name }»?

# Delete dialog text under the title.
settings-m-skills-delete-note = La competenza non sarà più disponibile per le nuove attività su nessuna macchina dell’account. L’operazione è irreversibile.

# Count of an agent's own skills, next to its name.
settings-m-skills-counted = { $count ->
    [0] Nessuna competenza
    [one] { $count } competenza
   *[other] { $count } competenze
}

# Where an agent keeps its skills, one folder. { $directory } is a path in backticks, drawn as code.
settings-m-skills-looks-in-one = Cerca in { $directory }.

# Where an agent keeps its skills, several folders. { $first } is a comma-separated list of paths in backticks, { $last } the final one.
settings-m-skills-looks-in-many = Cerca in { $first } e { $last }.

# Skill editor title for a new Skill.
settings-m-skills-new-title = Nuova competenza

# Skill editor title for an existing Skill. { $name } is the Skill's name.
settings-m-skills-edit-title = Modifica { $name }

# Where on macOS the user turns Concierge back on after turning it off. Match the wording of the system's own Settings app.
settings-m-open-at-login-login-items = Impostazioni di Sistema › Generali › Elementi login ed estensioni

# Open at login row where a Nix configuration decides.
settings-m-open-at-login-managed-by-nix = Gestito dalla configurazione Nix.

# Open at login row when the user turned the Mac app off in System Settings. { $where } is the System Settings path.
settings-m-open-at-login-system-settings = Concierge è disattivato in { $where }. Riattivalo da lì.

# Open at login row on Linux where home-manager decides. { $option } is a home-manager option name.
settings-m-open-at-login-nix-linux = Modifica con `{ $option }`.

# Open at login row on macOS where a Nix configuration decides.
settings-m-open-at-login-nix-mac = Modifica l’opzione nella sezione della configurazione Nix che avvia Concierge.

# Open at login row when the AppImage leaves the autostart entry to another installation.
settings-m-open-at-login-other-installation = Su questo computer Concierge è installato anche in un altro modo, ad esempio con home-manager. L’AppImage lascia intatta quell’installazione. Modifica l’opzione nella relativa configurazione.

# Open at login row on Linux for a build that is neither the AppImage nor started by Nix.
settings-m-open-at-login-nothing-linux = L’avvio all’accesso è disponibile per l’AppImage e per Concierge installato tramite Nix. Questa build non lo supporta.

# Open at login row on macOS for a binary run outside its app bundle.
settings-m-open-at-login-nothing-mac = L’avvio all’accesso richiede Concierge.app nella cartella Applicazioni. Questa build è in esecuzione fuori dal pacchetto dell’app.

# Recovery key field, while it is empty. Shows the shape of the key; keep the groups of four.
# Same as English.
settings-m-keys-placeholder = XXXX-XXXX-XXXX-…

# Recovery key row while signing in to an Account that exists already.
settings-m-keys-sign-in-key-line = La chiave cifra tutti i dati dell’account. Senza la chiave, questa macchina può accedere all’account ma non sincronizza i dati.

# Row that unlocks an Account. The key is 32 letters and digits.
settings-m-keys-unlock-line = Le 32 lettere e cifre che hai annotato.

# Fingerprint row in Settings. Collaborators are the people a Task is shared with.
settings-m-keys-fingerprint-line = È l’impronta che vedono i collaboratori. Se quella che vedono non coincide, attendi che corrisponda prima di condividere.

# Recovery key row of an Account that can make a new key.
settings-m-keys-recovery-row-line = Consente di usare questo account su una nuova macchina.

# Dialog title before a new Recovery key replaces the old one.
settings-m-keys-new-key-title = Creare una nuova chiave di recupero?

# Dialog note under the new-key question.
settings-m-keys-new-key-note = La chiave di recupero attuale smetterà di funzionare. Una nuova macchina potrà leggere l’account solo usando la nuova chiave. Le macchine già connesse continueranno a sincronizzarsi.

# Title of the screen that shows a Recovery key made with the Account.
settings-m-keys-save-title = Salva la chiave di recupero

# Title of the screen that shows a Recovery key that replaced another.
settings-m-keys-save-new-title = Salva la nuova chiave di recupero

# Line on the Recovery key screen saying what the key is for.
settings-m-keys-save-line = Una nuova macchina ha bisogno di questa chiave per leggere i dati dell’account. Conservala in un gestore di password o annotala. Questa è l’unica volta in cui viene mostrata.

# Line on the Recovery key screen saying the old key no longer works.
settings-m-keys-old-key-gone = La vecchia chiave di recupero non è più valida.

# Warning on the Recovery key screen about losing the key.
settings-m-keys-loss-warning = Se perdi questa chiave e tutte le macchine connesse all’account, i dati andranno persi definitivamente. Nessuno potrà recuperarli, nemmeno chi gestisce il server.

# Checkbox label that has to be ticked before the Recovery key screen closes.
settings-m-keys-kept-label = L’ho conservata in un posto sicuro

# Line above the fingerprints in a shared Task's Collaborator list.
settings-m-keys-compare-line = Confronta ogni impronta con la persona interessata fuori da Concierge. Se le impronte non coincidono, una chiave potrebbe essere stata sostituita. Attendi che coincidano prima di condividere.

# Warning under a Collaborator whose key changed after they were invited.
settings-m-keys-changed-since-invited = La sua chiave è cambiata dopo l’invito. Verifica questa impronta con la persona prima di condividere altro.

# Warning under the Task's starter whose key changed after the Collaborator joined.
settings-m-keys-changed-since-joined = La sua chiave è cambiata dopo il tuo ingresso. Verifica questa impronta con la persona prima di condividere altro.

# Line under the Recovery key screen's title. { $email } is the Account's email, { $host } the server.
settings-m-keys-for-line = Per `{ $email }` su `{ $host }`.

# Defaults for new Tasks, error line when a change failed. { $error } is the daemon's reason.
settings-m-defaults-change-failed = Impossibile cambiare le impostazioni predefinite. Riprova. ({ $error })

# Network settings, error line when a change to the hosts failed. { $error } is the daemon's reason.
settings-m-network-change-failed = Impossibile modificare gli host. Riprova. ({ $error })

# Skills section, error line when turning a Skill on or off failed. { $error } is the daemon's reason.
settings-m-skills-toggle-failed = Impossibile attivare o disattivare la competenza. Riprova. ({ $error })

# Skills section, error line when deleting a Skill failed. { $error } is the daemon's reason.
settings-m-skills-delete-failed = Impossibile eliminare la competenza. Riprova. ({ $error })

# Skills section, error line when reading a Skill failed. { $error } is the daemon's reason.
settings-m-skills-read-failed = Impossibile leggere la competenza. ({ $error })

# Storage settings, error line when removing a Task from the Sync server failed. { $error } is the reason.
settings-m-storage-remove-failed = Impossibile rimuovere l’attività dal server. Riprova. ({ $error })

# Storage settings, error line when moving files to the trash failed. { $error } is the reason.
settings-m-storage-trash-failed = Impossibile spostarli nel cestino. Riprova. ({ $error })

# Storage settings, error line when moving deleted Tasks' files to the trash failed. { $error } is the reason.
settings-m-storage-bulk-trash-failed = Impossibile spostare i file nel cestino. ({ $error })

# Open at login row, error line when changing the setting failed. { $error } is the reason.
settings-m-open-at-login-change-failed = Impossibile modificare l’avvio di Concierge all’accesso. Riprova. ({ $error })

# Open at login row, error line when reading what starts at login failed. { $error } is the reason.
settings-m-open-at-login-read-failed = Impossibile leggere le impostazioni di avvio all’accesso. ({ $error })

## Settings panes: General, Hotkeys, Network, Storage, Skills, About, Defaults, Ensemblr Bridge, Connectors, and the parts they share.

# General pane, the Open at login row's description.
settings-general-open-at-login-description = Avvia Concierge quando accedi.

# General pane, under the Startup heading (macOS).
settings-general-startup-line-macos = All’accesso Concierge si avvia nella barra dei menu senza aprire finestre. Le automazioni si eseguono all’accesso anche se questa opzione è disattivata.

# General pane, under the Startup heading (Linux).
settings-general-startup-line-other = All’accesso Concierge si avvia nell’area di notifica senza aprire finestre. Le automazioni si eseguono all’accesso anche se questa opzione è disattivata.

# General pane, shown while the system hasn't answered yet.
settings-general-checking = Verifica dell’avvio all’accesso…

# General pane, the locked value when a Nix configuration turns Open at login on; keep it short.
settings-general-on = Attivato

# General pane, the locked value when a Nix configuration turns Open at login off; keep it short.
settings-general-off = Disattivato

# General pane, the label of the Open at login row.
settings-general-open-at-login = Avvia all’accesso

# General pane, button that reads the login list again after a failure.
settings-general-try-again = Riprova

# General pane, the section heading.
settings-general-startup = Avvio

# Settings panes, button that loads a pane again after a failure.
settings-parts-try-again = Riprova

# Settings panes, the failure line: what failed, then why. $what is the pane's own sentence, $reason the daemon's words.
# Same as English.
settings-parts-failed-with-reason = { $what }: { $reason }

# About pane, under the name. { $version } is the version number.
settings-about-version = Versione { $version }

# About pane, row label for the build.
# Same as English.
settings-about-build = Build

# About pane, row label for how Concierge was installed.
settings-about-installed = Installazione

# About pane, row label for who made Concierge.
settings-about-creator = Autore

# About pane, row label for the application id.
settings-about-app-id = ID app

# About pane, row label for the background service.
settings-about-background-service = Servizio in background

# About pane, row label for the license.
settings-about-license = Licenza

# About pane, row label for the Rust crates' licenses.
settings-about-rust-crates = Crate Rust

# About pane, heading of the open source software section.
settings-about-open-source = Software open source

# About pane, button that copies the version info; keep it short.
settings-about-copy-version = Copia dati versione

# About pane, shown beside the Copy button for a moment after copying.
settings-about-copied = Copiato

# About pane, tooltip of the Quit button. { $keys } is the shortcut.
settings-about-quit-tooltip = Esci da Concierge ({ $keys })

# About pane, button that quits the app; keep it short.
settings-about-quit = Esci da Concierge

# Connectors pane, heading of the section with the default for every Task.
settings-connectors-default-title = Predefinito per tutte le attività

# Connectors pane, shown when reading the Connectors failed, before the reason.
settings-connectors-waiting-failed = Impossibile leggere i connettori

# Connectors pane, shown while the Connectors load.
settings-connectors-waiting-loading = Lettura dei connettori…

# Connectors pane, button that shows or hides how a Connector starts and its tools' own names.
settings-connectors-technical = Dettagli tecnici

# Connectors pane, shown under an open Connector that listed no tools.
settings-connectors-no-tools = All’ultima connessione non ha offerto strumenti.

# Connectors pane, in an opened Connector that isn't connected and has no known tools.
settings-connectors-tools-once-connected = I suoi strumenti compaiono quando si connette.

# Connectors pane, button that shows or hides a Connector's tools. { $count } is how many.
settings-connectors-tools-count = Strumenti · { $count }

# Ensemblr Bridge pane, the line under the default section's heading.
settings-ensemblr-default-line = Vale per tutte le attività, salvo impostazioni diverse nel progetto o nella singola attività. L’attività richiede anche un progetto Ensemblr collegato. Collegalo dalla scheda Ensemblr del progetto o con il pulsante Bridge nel campo di composizione.

# Ensemblr Bridge pane, the line under the Messages heading.
settings-ensemblr-messages-line = Gli agenti Ensemblr possono scrivere a un’attività qui.

# Ensemblr Bridge pane, heading of the section that says how Ensemblr is.
settings-ensemblr-status = Stato

# Ensemblr Bridge pane, heading of the section with the default for every Task.
settings-ensemblr-default-title = Predefinito per tutte le attività

# Ensemblr Bridge pane, heading of the section that picks the Task that takes Ensemblr's agents' messages.
settings-ensemblr-messages = Messaggi

# Defaults pane, shown when reading the defaults failed, before the reason.
settings-defaults-waiting-failed = Impossibile leggere le impostazioni predefinite

# Defaults pane, shown while the defaults load.
settings-defaults-waiting-loading = Lettura delle impostazioni predefinite…

# Defaults pane, the Harness row's description.
settings-defaults-harness-line = L’agente usato dalle nuove attività. Puoi cambiarlo fino al primo messaggio dell’attività.

# Defaults pane, under the model section's heading.
settings-defaults-model-line = Modello e livello di ragionamento delle nuove attività di Claude Code. Le attività degli altri agenti partono con le rispettive impostazioni predefinite. Se il modello non offre il livello scelto, usa quello più vicino.

# Defaults pane, heading of the Access level section.
settings-defaults-access-title = Livello di accesso

# Defaults pane, under the Access level heading.
settings-defaults-access-line = Cosa può raggiungere una nuova attività.

# Defaults pane, heading of the Approval mode section.
settings-defaults-approval-title = Modalità di approvazione

# Defaults pane, under the Approval mode heading. Ask, Auto and Never ask are the mode names.
settings-defaults-approval-line = Stabilisce se una nuova attività chiede conferma prima di agire. Con «Chiedi» e «Automatico», le azioni fuori dal livello di accesso richiedono conferma. Con «Non chiedere mai», vengono rifiutate.

# Defaults pane, heading of the Grants section.
settings-defaults-grants-title = Autorizzazioni

# Defaults pane, under the Grants heading.
settings-defaults-grants-line = Cosa può raggiungere una nuova attività oltre al suo livello di accesso.

# Defaults pane, the Model row's description when the chosen model has none.
settings-defaults-model-fallback = Il modello con cui parte una nuova attività.

# Defaults pane, label of the Model row.
settings-defaults-model = Modello

# Defaults pane, title of the section on the Subagents a Task's agent starts.
settings-defaults-agents-title = Sottoagenti

# Defaults pane, under that title.
settings-defaults-agents-line = Agenti che l’agente di un’attività avvia per dividersi il lavoro. Una modifica vale per ogni attività su questo computer dal suo prossimo turno.

# Defaults pane, label of the switch that lets a Task's agent start Subagents on other agents than its own, such as Codex from Claude Code.
settings-defaults-cross-harness = Orchestrazione tra Harness

# Defaults pane, that switch's description.
settings-defaults-cross-harness-line = L’agente di un’attività può avviare sottoagenti su qualsiasi agente installato qui. Se è disattivata, può avviarli solo sul proprio.

# Defaults pane, label of the switch for the Subagents an agent has itself. `{ $harness }` is its name, such as Codex.
settings-defaults-native-subagents = Sottoagenti propri di { $harness }

# Defaults pane, that switch's description.
settings-defaults-native-subagents-line = { $harness } può avviare sottoagenti anche con i propri strumenti. Se è disattivato, li avvia solo tramite Concierge.

# Defaults pane, label of the row for Muse Code's Contributor mode, a setting of Muse Code's own.
settings-defaults-contributor = Modalità Contributor

# Defaults pane, the Contributor mode row's description.
settings-defaults-contributor-line = Con un abbonamento a Muse, Meta può addestrare i suoi modelli con i tuoi prompt, il codice e le risposte. In cambio ottieni più utilizzo.

# Defaults pane, Contributor mode: the choice that follows Muse Code's own setting.
settings-defaults-contributor-as-in-muse = Come in Muse Code

# Under that choice in the menu. /settings is a command in Muse Code; keep it.
settings-defaults-contributor-as-in-muse-line = Segue l’impostazione di /settings in Muse.

# Defaults pane, Contributor mode: the choice that turns it off for every Muse Code Task.
settings-defaults-contributor-off = Disattivata

# Under that choice in the menu.
settings-defaults-contributor-off-line = Meta non usa per l’addestramento ciò che inviano le tue attività. Vale dal prossimo avvio di un’attività.

# Defaults pane, heading of the model and thinking level section.
settings-defaults-model-title = Modello e livello di ragionamento

# Defaults pane, label of the Harness row.
# Same as English.
settings-defaults-harness = Harness

# Defaults pane, label of the Thinking level row.
settings-defaults-thinking = Livello di ragionamento

# Defaults pane, label of the switch that makes a Task's last level or mode the default.
settings-defaults-follow = Usa l’ultima scelta

# Hotkeys pane, the recorder's button text while it waits for the new keys; keep it short, it sits in a button.
settings-hotkeys-recording = Premi la nuova scorciatoia · Esc annulla

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Linux keyboards.
settings-hotkeys-needs-modifier-linux = Tieni premuto Ctrl, Alt o Super insieme al tasto, oppure usa un tasto funzione.

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Mac keyboards.
settings-hotkeys-needs-modifier-mac = Tieni premuto Control, Option o Command insieme al tasto, oppure usa un tasto funzione.

# Hotkeys pane, what an unbound global shortcut shows; keep it short.
settings-hotkeys-not-set = Non impostata

# Hotkeys pane, under a global shortcut whose keys change only in the desktop's settings.
settings-hotkeys-change-in-desktop = Modificala nelle impostazioni della tastiera del desktop.

# Hotkeys pane, macOS: under a global shortcut that couldn't be registered.
settings-hotkeys-keys-taken = Un’altra app usa già questi tasti. Puoi ancora aprire il pannello rapido dall’icona nella barra dei menu.

# Hotkeys pane, macOS: under a shortcut other than the Quick panel's that couldn't be registered.
settings-hotkeys-keys-taken-other = Un’altra app usa già questi tasti.

# Hotkeys pane, heading of the global shortcuts section.
settings-hotkeys-global-title = Scorciatoie globali

# Hotkeys pane, under the global shortcuts heading.
settings-hotkeys-global-line = Queste scorciatoie sono gestite dal desktop. Funzionano da qualsiasi app mentre Concierge è in esecuzione.

# Hotkeys pane, macOS: under the global shortcuts heading.
settings-hotkeys-global-line-mac = Concierge imposta queste scorciatoie. Funzionano da qualsiasi app mentre è in esecuzione.

# Hotkeys pane, heading of the section that picks the key that sends a message.
settings-hotkeys-send-title = Invia messaggi con

# Hotkeys pane, under the Send messages with heading.
settings-hotkeys-send-line = Nella finestra principale e nel pannello rapido.

# Hotkeys pane, button that resets every in-app shortcut.
settings-hotkeys-reset-all = Ripristina tutti i valori predefiniti

# Hotkeys pane, heading of the in-app shortcuts section.
settings-hotkeys-in-app-title = Scorciatoie dell’app

# Hotkeys pane, under the in-app shortcuts heading.
settings-hotkeys-in-app-line = Fai clic su una scorciatoia o selezionala con Invio, poi premi i nuovi tasti.

# Hotkeys pane, tooltip of a shortcut's keys button. { $command } is the command's name.
settings-hotkeys-change-for = Cambia la scorciatoia per { $command }

# Hotkeys pane, tooltip of the button that resets one shortcut. { $keys } are its default keys.
settings-hotkeys-back-to = Ripristina { $keys }

# Hotkeys pane, shown while the global shortcuts are being set up.
settings-hotkeys-setting-up = Configurazione…

# Hotkeys pane, button that opens the desktop's shortcut settings; keep it short.
settings-hotkeys-change = Cambia…

# Hotkeys pane, warning when the desktop's shortcut settings couldn't be opened. { $failure } is the reason.
settings-hotkeys-settings-failed = Impossibile aprire le impostazioni delle scorciatoie del desktop. ({ $failure })

# Hotkeys pane, the value of a global shortcut that is turned off; keep it short.
settings-hotkeys-off = Disattivato

# Hotkeys pane, under a turned-off global shortcut. { $switch } is an environment variable name.
settings-hotkeys-turned-off = Disattivato da { $switch }.

# Hotkeys pane, above the command to bind by hand.
settings-hotkeys-bind-by-hand = Associa questo comando a un tasto nelle impostazioni del desktop:

# Network pane, button that adds a refused host to the allowed hosts; keep it short.
settings-network-add = Aggiungi

# Network pane, button that hides the refused hosts; keep it short.
settings-network-dismiss = Ignora

# Network pane, heading of the section that lists hosts a Task's proxy refused.
settings-network-refused-title = Tentativi bloccati

# Network pane, shown in an empty host list the user can add to.
settings-network-none-yet = Ancora nessuno.

# Network pane, shown in an empty host list the user can't change.
settings-network-none = Nessuno.

# Network pane, heading of the section with the hosts the user allows.
settings-network-your-hosts-title = I tuoi host

# Network pane, heading of the section with the hosts each Connector may reach.
settings-network-connectors-title = Connettori

# Network pane, row label for the hosts every level may reach.
settings-network-every-level = Tutti i livelli

# Network pane, row label for the hosts Folder access adds.
settings-network-folder-access-adds = In più con l’accesso alla cartella

# Network pane, heading of the section with the hosts that are always allowed.
settings-network-built-in-title = Integrati

# Network pane, row label for the path of the settings file.
# Same as English.
settings-network-file = File

# Network pane, row label for the path a settings file link points to.
settings-network-links-to = Punta a

# Network pane, button that opens the settings file; keep it short.
settings-network-open-settings-file = Apri file impostazioni

# Network pane, note under the lists. { $path } is where the list is kept; the backticks show it in the code font.
settings-network-kept-in = Concierge conserva questo elenco in `{ $path }`.

# Network pane, button that reads the network settings again; keep it short.
settings-network-try-again = Riprova

# Network pane, shown when the settings couldn't be read. { $failure } is the reason.
settings-network-load-failed = Impossibile leggere le impostazioni di rete. Riprova. ({ $failure })

# Network pane, shown while the network settings load.
settings-network-loading = Lettura delle impostazioni di rete…

# Network pane, tooltip of the button that takes a host out of a list.
settings-network-remove = Rimuovi

# Network pane, label before the paths a Connector may read; keep it short, it has a fixed width.
settings-network-reads = Legge

# Network pane, label before the paths a Connector may write; keep it short, it has a fixed width.
settings-network-writes = Scrive

# Network pane, Pictures section, the switch row's description.
settings-network-pictures-load-line = Mostra le immagini collegate nelle risposte. Concierge scarica ogni immagine una sola volta, tramite una connessione sicura e senza cookie, e la conserva con l’attività. Se disattivi l’opzione, seleziona «Carica immagine» per ciascuna immagine.

# Network pane, Pictures section, under its heading.
settings-network-pictures-line = Le immagini nelle risposte provengono dalle tue cartelle, dai file di un’attività e dal web.

# Network pane, Pictures section, label of the switch row.
settings-network-pictures-load = Carica immagini dal web

# Network pane, heading of the Pictures section.
settings-network-pictures-title = Immagini

# Skills pane, shown when listing the Skills failed, before the reason.
settings-skills-waiting-failed = Impossibile elencare le competenze

# Skills pane, shown while the Skills load.
settings-skills-waiting-loading = Lettura delle competenze…

# Skills pane, button that starts a new Skill; keep it short.
settings-skills-new = Nuova competenza

# Skills pane, heading of the section with the Skills every agent gets.
settings-skills-concierge-title = Competenze di Concierge

# Skills pane, heading of the section with the skills each installed agent keeps itself.
settings-skills-harnesses-title = Competenze dei singoli agenti

# Skills pane, button that hides a refusal message; keep it short.
settings-skills-dismiss = Ignora

# Skills pane, under a Skill's description when the Machine has several Accounts. { $account } is the Account's name.
# Same as English.
settings-skills-in-account = In { $account }

# Skills pane, tooltip of the button that moves a Skill to another Account.
settings-skills-move = Sposta in un altro account…

# Skills pane, tooltip of the button that edits a Skill.
settings-skills-edit = Modifica

# Skills pane, tooltip of the button that deletes a Skill. The dots mean a question follows.
settings-skills-delete = Elimina…

# Skills pane, the editor's line under its title. name: and description: are the SKILL.md front matter keys, which stay as they are.
settings-skills-editor-line = Il contenuto completo di SKILL.md. Nelle intestazioni, name: indica il nome della competenza e description: indica quando un agente dovrebbe usarla.

# Skills pane, the editor's label before the Account picker.
# Same as English.
settings-skills-account = Account

# Skills pane, editor button that saves the Skill; keep it short.
settings-skills-save = Salva

# Skills pane, editor button that closes the editor without saving; keep it short.
settings-skills-cancel = Annulla

# Skills pane, the confirm button of the dialog that deletes a Skill; keep it short.
settings-skills-delete-confirm = Elimina

# Storage pane, shown when measuring failed, before the reason.
settings-storage-waiting-failed = Impossibile calcolare quanto spazio occupa Concierge sul disco

# Storage pane, shown while the daemon measures.
settings-storage-waiting-loading = Calcolo dello spazio occupato da Concierge sul disco…

# Storage pane, label of the measure-again button while it measures; keep it short.
settings-storage-measuring = Calcolo…

# Storage pane, label of the button that measures again; keep it short.
settings-storage-refresh = Aggiorna

# Storage pane, button that hides the notices after a move to the trash; keep it short.
settings-storage-dismiss = Ignora

# Storage pane, warning heading over the files the daemon kept. { $what } is a count with its noun, such as "2 files".
settings-storage-stayed = Non è stato possibile spostare { $what }:

# Storage pane, the cleanup row's description when no deleted Task has files left.
settings-storage-nothing-to-clean = Niente da ripulire.

# Storage pane, button that opens the question about cleaning up deleted Tasks; keep it short.
settings-storage-clean-up = Ripulisci…

# Storage pane, label of the cleanup row.
settings-storage-deleted-files = File delle attività eliminate

# Storage pane, heading of the cleanup section.
settings-storage-cleanup-title = Ripulisci le attività eliminate

# Storage pane, button that opens the question about removing every orphan; keep it short.
settings-storage-remove-all = Rimuovi tutto…

# Storage pane, title of the question about removing every orphan.
settings-storage-remove-orphans-title = Rimuovere tutti i file orfani?

# Storage pane, heading of the orphans section.
settings-storage-orphans-title = File orfani

# Storage pane, heading of the speech model section.
settings-storage-speech-title = Modelli vocali

# Storage pane, title of the question about cleaning up deleted Tasks.
settings-storage-cleanup-question = Ripulire le attività eliminate?

# Storage pane, tooltip of the button that opens a file or folder.
settings-storage-open = Apri

# Storage pane, tooltip of the button that shows a file or folder in the file manager.
settings-storage-show = Mostra nel gestore file

# Storage pane, tooltip of the button that moves a file or folder to the trash.
settings-storage-move-to-trash = Sposta nel cestino

# Storage pane, title of the question before moving one file or folder to the trash. { $name } is its name.
settings-storage-move-question = Spostare «{ $name }» nel cestino?

# Storage pane, button that opens the question about deleting the picked Tasks; keep it short.
settings-storage-delete = Elimina…

# Storage pane, heading of the totals section.
settings-storage-on-disk = Su disco

# Storage pane, small text after the total size, as in "1.2 GB in total".
settings-storage-in-total = in totale

# Storage pane, the confirm button of the question about moving files to the trash; keep it short.
settings-storage-confirm-trash = Sposta nel cestino

# Storage pane, the confirm button of the question about deleting the picked Tasks; keep it short.
settings-storage-confirm-delete = Elimina

# Storage pane, beside a Task in the delete question when the Task is already deleted.
settings-storage-deleted-already = Già eliminata

# Storage pane, under the list in the trash questions. { $summary } is a count and a size, such as "3 items, 2.1 MB".
settings-storage-total = Totale: { $summary }

# Storage pane, shown in the Tasks list when the filters match no Task.
settings-storage-no-match = Nessuna attività corrispondente.

# Storage pane, shown in the Tasks list when the Tasks that remain keep no files.
settings-storage-no-files = Nessuna attività conserva dati sul disco.

# Storage pane, shown in the Tasks list when there are no Tasks.
settings-storage-no-tasks = Nessuna attività.

# Storage pane, heading of the Tasks section.
settings-storage-tasks-title = Attività

# Storage pane, label before the sort buttons.
settings-storage-sort-by = Ordina per

# Storage pane, button on a deleted Task that removes it from the Sync server.
settings-storage-remove-from-server = Rimuovi dal server

# Storage pane, the confirm button of the question about removing a Task from the Sync server; keep it short.
settings-storage-remove = Rimuovi

# Storage pane, small mark beside a deleted Task's title; keep it short.
settings-storage-deleted = Eliminata

# Storage pane, shown under an open Task that keeps no files.
settings-storage-nothing-on-disk = Nessun dato sul disco.

# Settings, the line under the Ensemblr Bridge page's title.
settings-view-ensemblr-intro = Permette alle attività di avviare e guidare gli agenti di Ensemblr e agli agenti di rispondere.

# Settings, tooltip of the Back button in the narrow header. (Esc) is the key that does the same.
settings-view-back-tip = Indietro (Esc)

# Settings, the word before the section's name in the narrow header; keep it short.
settings-view-title = Impostazioni

# Settings, the Back button at the top of the section list; keep it short.
settings-view-back = Indietro

## Settings, General pane: the Language section (ADR 0212).

# General pane, heading of the Language section.
settings-language-title = Lingua

# General pane, the label of the row that picks the language.
settings-language-row = Lingua

# General pane, the line under the Language row's label.
settings-language-description = La lingua dell’interfaccia di Concierge.

# General pane, first choice of the language picker: follow the computer's language. Other choices are language names in their own language and are not translated.
settings-language-system = Come il sistema

# General pane, heading of the dictation section.
settings-dictation-title = Dettatura

# General pane, label of the row that picks the speech model dictation uses.
settings-dictation-model = Modello vocale
