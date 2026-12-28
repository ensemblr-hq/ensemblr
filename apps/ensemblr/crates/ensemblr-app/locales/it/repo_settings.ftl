## The Repository Settings panes: Git, Scripts, Actions, Security and the layers behind each value.

# Shown when no Project is picked in the Repository Settings list.
repo-settings-no-project = Scegli un progetto nell’elenco a sinistra per vederne le impostazioni.
# Shown while the Project's settings load.
repo-settings-loading = Lettura delle impostazioni del progetto…
# Over a pane, when the values come from a Workspace's branch. $branch is the branch name. Keep the `backticks` and the file name.
repo-settings-reading-branch = I valori provengono da `.ensemblr/settings.toml` sul branch `{ $branch }`, dalle tue impostazioni per questo progetto e da config.json.
# Over a pane, when the values come from the Project's checkout. Keep the `backticks` and the file name.
repo-settings-reading-checkout = I valori provengono da `.ensemblr/settings.toml` nel checkout del progetto, dalle tue impostazioni per questo progetto e da config.json.
# Shown when the Project has no committed settings file. Keep the `backticks` and the file name.
repo-settings-no-file = Il progetto non ha `.ensemblr/settings.toml` nei commit. I valori provengono dalle tue impostazioni per questo progetto e da config.json.
# Shown when settings.toml doesn't parse. $line and $column say where. Keep the `backticks` and the file name.
repo-settings-unparseable = `.ensemblr/settings.toml` contiene un errore di sintassi alla riga { $line }, colonna { $column }. I suoi valori vengono ignorati e il file resta in sola lettura finché non lo correggi.

# A layer's name, as a row says where its value comes from. Keep file names as they are.
# Same as English.
repo-settings-source-worktreeinclude = .worktreeinclude
# Same as English.
repo-settings-source-committed = settings.toml
repo-settings-source-personal = il tuo valore
repo-settings-source-user-rule = una regola di config.json
# Same as English.
repo-settings-source-user-default = config.json
repo-settings-source-built-in = il valore predefinito

# Where a layered row's effective value comes from, in "In effect: value · from".
repo-settings-in-effect-default = predefinito
repo-settings-in-effect-override = il tuo valore personalizzato
# What a layered row leads with. $value is the value in effect, $from where it comes from.
repo-settings-in-effect = In uso: { $value } · { $from }

# The small label over the user's own field on a layered row.
repo-settings-your-override = Il tuo valore personalizzato
# Over a Setup or Archive field: it edits the file the repository shares.
repo-settings-script-shared = Condiviso in settings.toml
# The disclosure that hides the list of layers of a key.
repo-settings-layers-hide = Nascondi origine
# The disclosure that lists every layer of a key. $count is the number of layers.
repo-settings-layers-show = { $count ->
    [one] Impostato in { $count } posizione
   *[other] Impostato in { $count } posizioni
}
# A layer's own name in the list of layers.
repo-settings-layer-yours = Personali
# One layer in that list. $source is the layer's name, $value its value.
# Same as English.
repo-settings-layer-line = { $source }: { $value }
# The layer whose value is in effect, in that list.
repo-settings-layer-line-winning = { $source }: { $value }, in uso

# A setting's value shown as a word.
repo-settings-value-on = Attivato
repo-settings-value-off = Disattivato
# An empty list of values.
repo-settings-value-nothing = niente
# How many variables a setting holds. $count is the number.
repo-settings-variables = { $count ->
    [one] { $count } variabile
   *[other] { $count } variabili
}

# Section titles of the Git pane.
repo-settings-branches = Branch
repo-settings-archive-and-merge = Archivia e unisci
repo-settings-upstream = Push e issue
repo-settings-new-workspaces = Nuovi spazi di lavoro

# Git pane rows: each setting's label, then the line under it.
repo-settings-git-branch-from = Crea branch da
repo-settings-git-branch-from-hint = I nuovi spazi di lavoro partono da questo branch.
repo-settings-git-branch-prefix = Prefisso del branch
repo-settings-git-branch-prefix-hint = È il prefisso di ogni branch creato da uno spazio di lavoro.
repo-settings-git-remote = Repository remoto
repo-settings-git-remote-hint = Il repository remoto da cui gli spazi di lavoro eseguono il fetch e su cui eseguono il push.
repo-settings-git-delete-branch = Elimina il branch all’archiviazione
repo-settings-git-delete-branch-hint = L’archiviazione dello spazio di lavoro elimina il branch locale creato per esso. Il branch remoto rimane.
repo-settings-git-archive-after-merge = Archivia dopo il merge
repo-settings-git-archive-after-merge-hint = Lo spazio di lavoro viene archiviato dopo il merge della sua pull request o richiesta di merge.
# The Git pane's forge row: its label, then the line under it. Say that the host decides when it is left on automatic.
repo-settings-git-forge = Piattaforma
repo-settings-git-forge-hint = La piattaforma su cui si trova questo repository, quando il suo host non lo indica. GitLab self-managed richiede qui GitLab oppure un accesso con glab.
# The forge row's choices: the name, then the line under it. Keep each short.
repo-settings-git-forge-auto = Automatica
repo-settings-git-forge-auto-line = Decisa in base all’host
# Same as English.
repo-settings-git-forge-github = GitHub
repo-settings-git-forge-github-line = Pull request, tramite gh
# Same as English.
repo-settings-git-forge-gitlab = GitLab
repo-settings-git-forge-gitlab-line = Richieste di merge, tramite glab
repo-settings-git-forge-none = Nessuna
repo-settings-git-forge-none-line = Nessuna pull request o richiesta di merge
# The forge section's title in the Git pane.
repo-settings-forge = Piattaforma
repo-settings-git-update-base = Aggiorna il branch di base dopo il merge
repo-settings-git-update-base-hint = Dopo il merge il branch di base locale avanza in fast-forward. Se ha commit propri rimane com’è.
repo-settings-git-set-upstream = Imposta l’upstream durante il push
repo-settings-git-set-upstream-hint = Un semplice git push da un nuovo spazio di lavoro imposta l’upstream del suo branch.
repo-settings-git-upstream-issues = Issue del repository di origine
repo-settings-git-upstream-issues-hint = In un fork, le issue provengono dal repository di origine.
repo-settings-git-files-to-copy = File da copiare
repo-settings-git-files-to-copy-hint = File ignorati che il nuovo spazio di lavoro copia dal checkout. Separa i pattern con virgole.

# What a text field shows while it is empty and has nothing to fall back to.
repo-settings-not-set = Non impostato
# Branch from's first choice. $branch is the branch the layers below set.
repo-settings-branch-from-default = Predefinito ({ $branch })
repo-settings-branch-from-default-hint = Usa il branch di settings.toml o di config.json.
repo-settings-branch-from-project-default = Branch predefinito del progetto
repo-settings-branch-from-project-default-hint = Il branch predefinito del repository remoto.
# The first choice of a switch a layer below may decide.
repo-settings-follow-on = Predefinito (attivato)
repo-settings-follow-off = Predefinito (disattivato)
repo-settings-follow = Predefinito
repo-settings-follow-hint = Usa il valore di settings.toml, di config.json o quello predefinito.
# A switch's own choices.
repo-settings-switch-on = Attivato
repo-settings-switch-off = Disattivato
repo-settings-switch-hint = Vale per questo progetto a prescindere da config.json.
repo-settings-committed-switch-hint = Salvato nel settings.toml dello spazio di lavoro.

# The Scripts pane: the row that names the Workspace written to, then its line.
repo-settings-writes-to = Salva in
repo-settings-writes-to-hint = Le modifiche vengono salvate nel settings.toml di questo spazio di lavoro. Arrivano al progetto dopo il merge del suo branch.

# A Workspace picker with none chosen.
repo-settings-choose-workspace = Scegli uno spazio di lavoro
# The default run script picker with none set.
repo-settings-no-default-script = Nessuno
# A Workspace in that picker. $branch is its branch name; a long one is cut to 30 characters, so keep this short.
repo-settings-on-branch = Sul branch { $branch }
# Title shown when there is no live Workspace to write scripts onto.
repo-settings-no-workspace-title = Nessuno spazio di lavoro in cui salvare
# Why there is no Workspace to write to. Keep the `backticks` and the file name.
repo-settings-no-workspace = Gli script si salvano in `.ensemblr/settings.toml` nello spazio di lavoro e arrivano al progetto dopo il merge del branch. Ensemblr non scrive nel checkout del progetto.
# Button: make a Workspace and stay here to write to it.
repo-settings-new-workspace = Crea uno spazio di lavoro per gli script
# The same button while the Workspace is being made.
repo-settings-creating-workspace = Creazione…
# Section title for the lifecycle scripts.
repo-settings-lifecycle = Ciclo di vita
# The setup script's row: label, then the line under it.
repo-settings-setup = Configurazione
repo-settings-setup-hint = Viene eseguito all’apertura dello spazio di lavoro se è cambiata una delle sue dipendenze.
# The archive script's row: label, then the line under it.
repo-settings-archive = Archiviazione
repo-settings-archive-hint = Viene eseguito prima di archiviare lo spazio di lavoro.
# A command field's empty text.
repo-settings-no-command = Nessun comando
# The run mode row: label, then the line under it.
repo-settings-run-mode = Esegui gli script in
repo-settings-run-mode-hint = Indica se uno script di esecuzione può essere avviato in più spazi di lavoro contemporaneamente.
# A run mode's name, then the line under it.
repo-settings-run-mode-concurrent = Più spazi di lavoro alla volta
repo-settings-run-mode-concurrent-hint = Avviare uno script non lo ferma negli altri spazi di lavoro.
repo-settings-run-mode-nonconcurrent = Uno spazio di lavoro alla volta
repo-settings-run-mode-nonconcurrent-hint = L’avvio di uno script ferma gli script di esecuzione negli altri spazi di lavoro del progetto.
# The "run after setup" row: label, then the line under it.
repo-settings-auto-run = Esegui dopo la configurazione
repo-settings-auto-run-hint = Avvia lo script di esecuzione predefinito al termine della configurazione.

# Section title of the Run scripts list.
repo-settings-run-scripts = Script di esecuzione
# The line under that title. "Run tab" is the Dock's tab of that name.
repo-settings-run-scripts-line = Comandi avviati dalla scheda Esegui del dock.
# Shown when the Project has no run script yet.
repo-settings-no-run-scripts = Non ci sono ancora script di esecuzione.
# A run script's line when it is the default and has places. $places is a comma-separated list of places.
repo-settings-run-script-default-available = Lo script predefinito. Disponibile in { $places }.
# A run script's line when it is the default.
repo-settings-run-script-default = Lo script predefinito.
# A run script's line. $places is a comma-separated list of places.
repo-settings-run-script-available = Disponibile in { $places }.
# The default script's row: label, then the line under it.
repo-settings-default-script = Script predefinito
repo-settings-default-script-hint = Il dock avvia questo script per primo. Lo usa anche Esegui dopo la configurazione.
# The icon picker's tooltip. $icon is the icon's name, such as "Shield check".
repo-settings-icon-tip = Icona: { $icon }
# Remove a run script (a button's accessible label). $name is the script's name.
repo-settings-remove = Rimuovi { $name }
# The question before removing a run script. $name is the script's name.
repo-settings-remove-question = Rimuovere { $name }?
# The remove button.
repo-settings-remove-button = Rimuovi
# Shown when a new script has no name.
repo-settings-needs-name = Dai un nome allo script.
# Shown when a new script has no command.
repo-settings-needs-command = Indica il comando che lo script deve eseguire.
# Shown when a new script's name is already used.
repo-settings-name-taken = Uno script di esecuzione ha già quel nome.
# Shown when a request is made while the computer that holds the Project isn't connected.
repo-settings-not-connected = Il computer che ospita questo progetto è scollegato. Non è stato letto né salvato alcun dato.
# Shown when the settings file changed since it was read.
repo-settings-scripts-changed = Il file è cambiato dopo la lettura e il salvataggio è stato annullato. Ripeti la modifica.
# The line under the question before removing a run script. Keep the file name.
repo-settings-remove-script-line = Viene rimosso dal settings.toml di questo progetto. Per ripristinarlo, aggiungilo di nuovo.
# The new script's name field label.
repo-settings-new-name = Nome
# The new script's command field label.
repo-settings-new-command = Comando
# The button that adds the new script.
repo-settings-add = Aggiungi
# The new script's row: label, then the line under it. "dev" is an example script name.
repo-settings-add-script = Aggiungi uno script di esecuzione
repo-settings-add-script-hint = Un nome, come dev, e il comando che esegue.

# Settings file pane: the section about edits made in the checkout.
repo-settings-stranded-section = Modifiche nel checkout
# The checkout's file has edits that are on no branch. Keep the `backticks` and the file name.
repo-settings-stranded = Il file `.ensemblr/settings.toml` del checkout contiene modifiche che non sono su alcun branch. Pubblicale in uno spazio di lavoro. Arriveranno al progetto dopo il merge del branch.
# Nothing is stranded in the checkout. Keep the `backticks` and the file name.
repo-settings-not-stranded = Il file `.ensemblr/settings.toml` del checkout corrisponde all’ultimo commit. Nessuna modifica da pubblicare.
# The Workspace picker's row here: label, then the line under it.
repo-settings-publish-to = Pubblica in
repo-settings-publish-to-hint = Lo spazio di lavoro in cui salvare le modifiche del checkout in settings.toml.
# Button: preview the merge.
repo-settings-preview = Anteprima del merge

# Button: publish the checkout's edits onto a Workspace. $workspace is its name.
repo-settings-publish = Pubblica in { $workspace }
# What the preview's diff is. $workspace is the Workspace's name. Keep the file name.
repo-settings-preview-heading = Righe che cambiano nel settings.toml di { $workspace }:
# The merge changes nothing. $workspace is the Workspace's name.
repo-settings-nothing-to-merge = { $workspace } ha già queste impostazioni. Nessun merge da eseguire.
# The merge conflicts. $count is the number of conflicts, $workspace the Workspace's name.
repo-settings-conflicted = { $count ->
    [one] Il merge ha { $count } conflitto. I file sono rimasti invariati. Modifica a mano il file di { $workspace }.
   *[other] Il merge ha { $count } conflitti. I file sono rimasti invariati. Modifica a mano il file di { $workspace }.
}
# Published, with where the old file is. $workspace is the Workspace's name, $path where its file from before is kept. Keep the `backticks`.
repo-settings-published = Pubblicato in { $workspace }. Il file precedente è in `{ $path }`.
# The restore row: label, then the line under it.
repo-settings-restore = Ripristina la copia del checkout
repo-settings-restore-hint = Riporta il file del checkout all’ultimo commit, quando le modifiche sono al sicuro in un branch.
# The restore button.
repo-settings-restore-button = Ripristina
# The question before restoring. Keep the `backticks` and the file name.
repo-settings-restore-question = Ripristinare `.ensemblr/settings.toml` del checkout all’ultimo commit? Prima verrà salvata una copia del file modificato.
# The restore dialog's confirm button.
repo-settings-restore-confirm = Ripristina
# The restore dialog's cancel button.
repo-settings-cancel = Annulla
# Restored, with where the edited copy is. $path is that copy's path. Keep the `backticks`.
repo-settings-restored = Ripristino completato. La copia modificata del checkout è in `{ $path }`.

# Actions pane: the line over the prompts. Keep the file name.
repo-settings-actions-line = Il testo personale si applica solo alle tue azioni. Il team usa il testo condiviso di settings.toml.
# Actions pane: the prompts' section title.
repo-settings-prompts = Prompt delle azioni
# A prompt's label, then the line under it.
repo-settings-prompt-code-review = Revisione del codice
repo-settings-prompt-code-review-hint = Guida l’azione del pulsante Rivedi.
repo-settings-prompt-create-pr = Crea pull request o richiesta di merge
repo-settings-prompt-create-pr-hint = Guida l’azione Crea pull request o richiesta di merge.
repo-settings-prompt-fix-errors = Correggi errori
repo-settings-prompt-fix-errors-hint = Guida l’azione Correggi errori.
repo-settings-prompt-resolve-conflicts = Risolvi conflitti
repo-settings-prompt-resolve-conflicts-hint = Guida l’azione Risolvi conflitti.
repo-settings-prompt-branch-rename = Nomi dei branch
repo-settings-prompt-branch-rename-hint = Guida gli agenti nella scelta dei nomi dei branch.
repo-settings-prompt-general = Ogni nuova chat
repo-settings-prompt-general-hint = Precede il primo messaggio di ogni nuova chat di questo progetto.
# The committed text's label. Keep the file name.
repo-settings-shared = Condiviso in settings.toml
# The chip of a prompt whose committed text applies. Keep the file name.
repo-settings-from-settings-toml = Da settings.toml
# Where the shared text comes from instead, when it isn't committed. $source is a layer's name.
repo-settings-shared-from = Da { $source }
# Shown when a prompt has no shared text.
repo-settings-no-shared = Nessun testo condiviso.

# The user's own text's label.
repo-settings-yours-label = Il tuo testo
# The user's own text's empty field.
repo-settings-yours-placeholder = Testo personale per questa azione
# Says that the user's own text wins over the shared text.
repo-settings-yours-wins = Il tuo testo sostituisce il testo condiviso solo per te.

# Security pane: the section title.
repo-settings-permission-mode = Modalità di autorizzazione
# The line under it.
repo-settings-permission-line = Decide cosa possono fare su questo computer gli agenti del progetto senza chiedere. La modalità dello spazio di lavoro ha precedenza.
# The choice that follows the lower layers. Keep the file name.
repo-settings-follow-config = Segui config.json
# The same choice naming the mode it gives now. $mode is a Permission mode's name.
repo-settings-follow-config-mode = Segui config.json: { $mode }
repo-settings-follow-config-hint = La modalità che config.json assegna a questo progetto.
# A Permission mode's name, then the line under it.
repo-settings-mode-workspace-trusted = Spazio di lavoro attendibile
repo-settings-mode-workspace-trusted-hint = Gli agenti operano liberamente nello spazio di lavoro. Per uscirne devono chiedere prima.
repo-settings-mode-approval-required = Approvazione richiesta
repo-settings-mode-approval-required-hint = Ogni scrittura richiede prima una conferma.
repo-settings-mode-read-only = Sola lettura
repo-settings-mode-read-only-hint = Gli agenti non cambiano nulla.

# Environment pane: the variables in effect.
repo-settings-variables-in-effect = In uso
# The line under them.
repo-settings-variables-in-effect-line = Variabili usate da agenti, script di esecuzione e terminali del progetto, con la loro origine.
# Shown when the Project has no variables.
repo-settings-no-variables = Nessuna variabile per questo progetto.
# A variable that is the user's own.
repo-settings-variable-yours = Tua
# A variable's source. $source is a layer's name.
repo-settings-variable-from = Da { $source }
# A variable's source when a higher layer hides the user's own. $from is the text of the source above.
repo-settings-variable-shadowed = { $from }, prevale sulla tua
# The user's own variables, as a section title.
repo-settings-yours = Personali
# The line under them. Keep NAME=value and the file names as they are.
repo-settings-yours-line = Una voce NAME=value per riga, per questo progetto su questo computer. Per ogni nome, settings.toml viene prima di queste voci, che a loro volta precedono config.json.
# A line that isn't NAME=value. $line is its number. Keep NAME=value as it is.
repo-settings-bad-variable = La riga { $line } non rispetta il formato NAME=value. Il nome può contenere lettere, cifre e _. Le modifiche non sono state salvate.
