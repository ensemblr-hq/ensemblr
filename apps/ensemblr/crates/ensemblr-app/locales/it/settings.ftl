## Phase 15's command labels, Settings pane names, theme names, and what a
## settings refusal or notice says.

# Menu and palette label: opens the Settings window.
settings-command-open-settings = Impostazioni…
# Menu and palette label: closes the Settings window.
settings-command-close-settings = Chiudi impostazioni
# Menu and palette label: opens Repository Settings.
settings-command-open-repo-settings = Impostazioni del repository…
# Menu and palette label: opens the command palette.
settings-command-show-palette = Palette dei comandi…
# Menu and palette label: runs the setup wizard.
settings-command-run-setup-wizard = Configurazione guidata…
# Menu and palette label: checks the setup again.
settings-command-recheck-setup = Ricontrolla la configurazione
# Menu and palette label: copies the diagnostics bundle to the clipboard.
settings-command-copy-diagnostics = Copia pacchetto di diagnostica
# Menu and palette label: opens the file config.json; keep config.json as it is.
settings-command-open-config-file = Apri config.json
# Menu and palette label: opens the Workspace in the user's primary editor.
settings-command-open-in-primary = Apri nell’editor
# Menu and palette label: opens the Open in menu.
settings-command-open-in-menu = Apri in…
# Palette label for opening in a specific app.
settings-command-open-in-target = Apri in
# Menu and palette label: copies the Workspace's path.
settings-command-copy-path = Copia percorso
# Menu and palette label: opens a repository from GitHub, GitLab or any git address as a Project.
settings-command-open-hosted-project = Apri repository…
# Menu and palette label: starts a Quick Start Project.
settings-command-quick-start = Avvio rapido…

# View's submenu of Settings panes.
settings-submenu-settings = Impostazioni
# View's submenu of themes.
settings-submenu-appearance = Aspetto

# A Settings pane's name, in the nav and after "Settings:" in the palette.
settings-pane-about = Informazioni
settings-pane-general = Generale
settings-pane-models = Modelli
settings-pane-harnesses = Harness
# The panes of environment variables. Not "Environments", so they don't read as the Environments pane of Machines.
settings-pane-variables = Variabili
# Same as English.
settings-pane-git = Git
settings-pane-appearance = Aspetto
settings-pane-integrations = Integrazioni
# The app menu's item that opens the Integrations pane.
settings-pane-integrations-menu = Integrazioni…
# The pane of Machines (Environments).
settings-pane-environments = Ambienti
settings-pane-diagnostics = Diagnostica
settings-pane-shortcuts = Scorciatoie
settings-pane-experimental = Sperimentale
settings-pane-secrets = Segreti

# The Repository pane that says which Linear and Kaneo issues belong to the repository.
settings-pane-issues = Issue
settings-pane-scripts = Script
settings-pane-settings-file = File di impostazioni
settings-pane-actions = Azioni
settings-pane-security = Sicurezza

# A theme's name. "Match System" follows the operating system's light or dark setting.
settings-theme-system = Come il sistema
settings-theme-light = Chiaro
settings-theme-dark = Scuro

# A refusal, shown in a toast or under the row it is about.
settings-failure-locked = Questa impostazione è gestita dalla tua organizzazione, quindi non puoi modificarla qui.
settings-failure-invalid = Quel valore non è valido per questa impostazione, quindi resta quello precedente.
settings-failure-not-writable = Gli agenti non possono modificare questa impostazione. Tu puoi farlo nelle impostazioni.
settings-failure-config-changed = config.json continuava a cambiare mentre Ensemblr lo salvava, quindi non è stato salvato nulla. Riprova.
# $variable is the name of an environment variable.
settings-failure-root-from-environment = { $variable } imposta la cartella radice, quindi non si può modificare qui.
settings-failure-unknown-open-target = Quell’app non c’è più. Aggiorna l’elenco e scegline un’altra.
settings-failure-launch-failed = L’app non si è avviata.
# $status is the exit status number.
settings-failure-launch-exited = L’app non si è avviata: è terminata con stato { $status }.
settings-failure-preview-stale = Le impostazioni sono cambiate dopo l’anteprima. Apri di nuovo l’anteprima del merge.
# $count is the number of conflicts.
settings-failure-merge-conflicted = { $count ->
        [one] Il merge ha { $count } conflitto, quindi nessuno dei due file è cambiato. Risolvilo a mano.
       *[other] Il merge ha { $count } conflitti, quindi nessuno dei due file è cambiato. Risolvili a mano.
    }
settings-failure-root-settings-staged = Il settings.toml del progetto ha modifiche in staging o in conflitto, quindi non è stato ripristinato.
# $forge is github, gitlab or other: the forge of the owner the repository was created under.
settings-failure-publish-failed = { $forge ->
    [github] GitHub non ha creato il repository, quindi non è stato creato nulla.
    [gitlab] GitLab non ha creato il repository, quindi non è stato creato nulla.
   *[other] Il provider non ha creato il repository, quindi non è stato creato nulla.
}

# Why a file wasn't written. $path is the file's path.
settings-write-permission-denied = Ensemblr non ha i permessi per scrivere { $path }.
settings-write-no-space = Il disco è pieno, quindi { $path } non è stato scritto.
settings-write-read-only = { $path } si trova su un disco in sola lettura.
settings-write-other = Ensemblr non è riuscito a scrivere { $path }. Il log riporta il motivo.

# Why a folder can't be the root.
settings-root-relative = Indica la cartella con il suo percorso completo.
settings-root-not-a-directory = Questo è un file, non una cartella.
settings-root-not-writable = Ensemblr non può scrivere in quella cartella.
# $entries is the number of other items in the folder.
settings-root-unmanaged-content = { $entries ->
        [one] Questa cartella contiene già { $entries } altro elemento. Scegli una cartella vuota o una che Ensemblr ha già usato.
       *[other] Questa cartella contiene già { $entries } altri elementi. Scegli una cartella vuota o una che Ensemblr ha già usato.
    }
settings-root-forbidden = Questa cartella appartiene a un’altra app, come Concierge. Scegline una diversa.

# A notice: why a new Project wasn't published to GitHub.
settings-notice-publish-gh-missing = Per ora il progetto resta su questo computer: gh non è installato.
settings-notice-publish-gh-signed-out = Per ora il progetto resta su questo computer: non hai effettuato l’accesso a gh.
settings-notice-publish-glab-missing = Per ora il progetto resta su questo computer: glab non è installato.
settings-notice-publish-glab-signed-out = Per ora il progetto resta su questo computer: in glab non hai effettuato l’accesso.
settings-notice-publish-owner-refused = Per ora il progetto resta su questo computer: quel proprietario non accetta nuovi repository.
# $forge is github, gitlab or other: the forge of the owner the repository was created under.
settings-notice-publish-failed = { $forge ->
    [github] Per ora il progetto resta su questo computer: GitHub si è rifiutato di crearlo.
    [gitlab] Per ora il progetto resta su questo computer: non è stato possibile completare la pubblicazione su GitLab. Il repository potrebbe esistere già lì; controllalo prima di riprovare.
   *[other] Per ora il progetto resta su questo computer: il provider si è rifiutato di crearlo.
}
# A notice after the root moved. $count is the number of repositories in the new root's repos folder that aren't Projects yet.
settings-notice-unregistered-clones = { $count ->
        [one] Un repository nella cartella repos della nuova radice non è ancora un progetto. Usa Apri progetto… per aggiungerlo.
       *[other] { $count } repository nella cartella repos della nuova radice non sono ancora progetti. Usa Apri progetto… per aggiungerli.
    }
# Open repository's title.
settings-open-title = Apri repository
# The label above its address field.
settings-open-address = Indirizzo del repository
# Its address field's placeholder. Say that owner/name, a group path, a host path or any git URL all work.
settings-open-filter = Cerca repository o incolla un indirizzo
# The label above its list, which holds the repositories of every forge the user is signed in to.
settings-open-recent = I tuoi repository
# What the list says while the forges answer.
settings-open-loading = Caricamento dei tuoi repository…
# What the list says when nothing matches the address.
settings-open-no-results = Nessun repository corrisponde. Incolla un indirizzo per clonarlo.
settings-gitlab-internal = Interno
# What the list says when the user isn't signed in to any forge. Calm, never an error: gh and glab are the tools.
settings-open-signed-out = Accedi a gh o glab per vedere i tuoi repository. Puoi comunque incollare un indirizzo per clonarlo.
# Quick start: the label above the owner select, which lists the owners of every forge the user is signed in to.
settings-quick-start-owner = Proprietario
# Same as English.
settings-forge-mark = { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] Git
} · { $host }
# The owner select while a forge is asked for its owners. $forge is `github` or `gitlab`.
settings-quick-start-loading = { $forge ->
    [gitlab] Richiesta dei tuoi gruppi a GitLab…
   *[github] Richiesta dei tuoi account a GitHub…
}
# The owner select's only choice when no forge is signed in.
settings-quick-start-this-computer = Solo questo computer
# Quick start's note under it. Neither forge is signed in; `gh` and `glab` are the commands.
settings-quick-start-local-only = Accedi con gh o glab e l’avvio rapido potrà pubblicare anche il progetto.
settings-quick-start-gitlab-you = { $path } (tu)
settings-command-open-repo-automations = Automazioni del repository…

# A Settings page: what agents remember.
settings-pane-memory = Memoria
