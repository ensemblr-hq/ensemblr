## Setup: each check's name, its pill and problem, its fix buttons, the footer's rollup, and the wizard's two project dialogs (Clone GitHub repo, Create Project).

# A setup check's name, in Setup, Diagnostics and the wizard.
# Same as English.
setup-name-config = config.json
setup-name-store = Archivio di Ensemblr
setup-name-root = Cartella radice
setup-name-shell = Shell di login
setup-name-keyring = Portachiavi
# Same as English.
setup-name-git = Git
# Same as English.
setup-name-forge-installed = { $forge ->
    [gitlab] GitLab CLI
   *[other] GitHub CLI
}
setup-name-forge-signed-in = { $forge ->
    [gitlab] Accesso a GitLab
   *[other] Accesso a GitHub
}
# Same as English.
setup-name-linear = Linear

# The name of Ensemblr's built-in test agent, shown where a Harness is named.
setup-harness-fake = Agente di test

# A check's state, as its pill says it. Keep each pill short.
setup-state-pending = Non controllato
setup-state-running = In verifica
setup-state-passed = Pronto
setup-state-failed = Da correggere

# A check's problem in a pill's few words, the same in Setup, Diagnostics and the wizard. Keep each short.
setup-word-config-unparseable = Illeggibile
setup-word-root = Non utilizzabile
setup-word-root-shared = Cartella in uso
setup-word-shell-fallback = PATH predefinito
setup-word-low-disk = Poco spazio
setup-word-keyring-unavailable = Non risponde
setup-word-keyring-fallback = Conservato in un file
setup-word-not-installed = Non installato
setup-word-git-old = Troppo vecchio per i worktree
setup-word-too-old = Troppo vecchia
setup-word-not-signed-in = Accesso non effettuato
setup-word-not-connected = Non connesso
setup-word-linear-reconnect = Richiede un nuovo accesso
setup-word-timed-out = Non ha risposto
setup-word-exited = Non riuscito

# A Harness check's problem in a pill's few words. Keep each short.
setup-word-harness-not-executable = Avvio impossibile
setup-word-harness-version-unreadable = Versione sconosciuta
setup-word-harness-no-models = Nessun modello

# A Harness that runs on a version older than any Ensemblr was tested with: muted, the same words in Setup, Diagnostics and Settings › Harnesses.
setup-untested = Funziona · versione non verificata

# The tooltip of the small mark beside a Harness whose version is newer than any Ensemblr was tested with. Reassuring: the Harness is Ready.
setup-newer = Questa versione è più recente di quelle verificate con Ensemblr. Dovrebbe funzionare normalmente, ma Ensemblr potrebbe non supportare completamente alcune nuove funzionalità.

# A Harness that answered but whose models couldn't be read, under its name in Setup and on the onboarding card.
setup-models-unreadable = Ha risposto, ma Ensemblr non è riuscito a leggerne i modelli.
# The pill of that Harness: quiet, as the footer says it. Keep it short.
setup-models-unreadable-state = Modelli illeggibili
# What Check again does for it, the line after that sentence.
setup-models-unreadable-next = Con Controlla di nuovo, Ensemblr gli richiede i modelli.

# The line over a sign-in command for a Workspace on another Environment, whose daemon this computer's Sign in can't reach. $environment is the Environment's name.
setup-run-on = Esegui questo comando su { $environment }:

# What a check that passed found, when it says nothing else.
setup-passed-config = Letto senza problemi.
setup-passed-store = Aperto.
setup-passed-root = Ensemblr può conservare i suoi cloni e gli spazi di lavoro qui.
setup-passed-shell = Ogni agente riceve il PATH della shell di login.
setup-passed-keyring = I segreti sono conservati nel portachiavi di sistema.
setup-passed-installed = Installato.
# $forge is the forge the CLI is for: github, gitlab or other.
setup-passed-forge-signed-in = { $forge ->
    [gitlab] Accesso effettuato su GitLab.
   *[other] Accesso effettuato su github.com.
}
setup-passed-harness = Installazione e accesso completati.
setup-passed-linear = Connesso.

# What a pending check waits for.
setup-pending-later = Disponibile in una versione successiva.
setup-pending-not-checked = Non ancora controllato.

# What a check that warns or fails found. $line and $column say where config.json stopped reading.
setup-problem-config-unparseable = config.json non è leggibile alla riga { $line }, colonna { $column }. Ensemblr usa la sua ultima copia valida finché non lo correggi.
# $dirs names the managed folders, such as "repos/ and workspaces/"; $count is how many there are.
setup-problem-root-shared = { $dirs } { $count ->
    [one] contiene già
   *[other] contengono già
} dei dati. Un’altra copia di Ensemblr potrebbe usare questa cartella.
setup-problem-shell-fallback = Impossibile leggere il PATH della shell di login. Gli agenti usano quello di Ensemblr.
# $free is a size such as "1.5 GB".
setup-problem-low-disk = Solo { $free } liberi dove Ensemblr conserva il suo archivio.
setup-problem-keyring-unavailable = Il portachiavi di sistema non risponde.
setup-problem-keyring-fallback = I segreti sono conservati in un file di Ensemblr, come hai scelto tu.
# $version is the installed Git version; $major and $minor the oldest one that works.
setup-problem-git-old = Git { $version } è precedente a { $major }.{ $minor }. Il merge dei worktree figli nel worktree di origine non è disponibile.
setup-problem-git-missing = Git non è installato. Ensemblr lo usa per gli spazi di lavoro.
# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-missing = { $forge ->
    [gitlab] La CLI di GitLab (glab) non è installata. Serve per usare le richieste di merge.
   *[other] La CLI di GitHub (gh) non è installata. Serve per usare le pull request.
}
# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-signed-out = { $forge ->
    [gitlab] Non hai effettuato l’accesso alla CLI di GitLab. Le richieste di merge non funzioneranno finché non lo fai.
   *[other] Non hai effettuato l’accesso alla CLI di GitHub. Le pull request non funzioneranno finché non lo fai.
}
# $hosts lists the GitLab hosts a Project needs glab to be signed in to, such as "gitlab.com, git.acme.dev".
setup-problem-glab-signed-out-hosts = Non hai effettuato l’accesso alla CLI di GitLab su { $hosts }. Le richieste di merge lì non funzioneranno finché non lo fai.
# $minimum is the oldest glab version that works, such as 1.122.0.
setup-problem-glab-old = glab è più vecchio di { $minimum }, la prima versione con cui Ensemblr può leggere chi ha effettuato l’accesso. Aggiornalo con Homebrew o dalla pagina di installazione di GitLab.
setup-problem-linear-not-connected = Nessun account Linear collegato.
setup-problem-linear-reconnect = { $count ->
    [one] { $count } account Linear da ricollegare.
   *[other] { $count } account Linear da ricollegare.
}
setup-problem-timed-out = Non ha risposto entro 10 secondi.
# $status is the exit status of the check's command.
setup-problem-exited = Il comando del controllo non è riuscito (stato { $status }).
setup-problem-exited-unknown = Impossibile eseguire il controllo.

# A Harness check's problem, as a sentence.
setup-harness-problem-not-installed = Non installato.
# $path is where Ensemblr looked for the program.
setup-harness-problem-not-executable = Impossibile eseguire { $path }.
setup-harness-problem-version-unreadable = Si è avviato ma non ha indicato la sua versione.
setup-harness-problem-not-signed-in = Accesso non effettuato.
setup-harness-problem-no-models = Non offre alcun modello che Ensemblr possa eseguire.
setup-harness-problem-probe-timed-out = Non ha risposto in tempo.
setup-harness-problem-untested = La versione { $version } non è ancora stata verificata con Ensemblr.

# A Harness older than Ensemblr can run, under its name. version: the oldest that works.
setup-harness-problem-too-old = Ensemblr richiede la versione { $version } o successiva.

# The managed folders, named, when there are none.
setup-managed-none = La cartella
# The managed folders, named, when there are two or more. $rest is the earlier names joined by commas, $last the final name.
setup-managed-list = { $rest } e { $last }

# A fix's button: runs a command the user copies. Keep it short.
setup-fix-run-in-terminal = Esegui in un terminale
# Says where a sign-in's terminal opened. $workspace is the Workspace's name.
setup-fix-terminal-started = Apri il dock in «{ $workspace }» per completare l’accesso.
# A fix's button: opens a page of instructions. Keep it short.
setup-fix-open-instructions = Apri istruzioni
# A fix's button; $pane is a Settings pane's name. Keep it short.
setup-fix-open-pane = Apri { $pane }
# A fix's button: opens config.json in the editor. Keep it short.
setup-fix-open-config = Apri config.json
# A fix's button: picks a program from disk. Keep it short.
setup-fix-choose-program = Scegli programma
# A fix's button: picks another root folder. Keep it short.
setup-fix-choose-root = Scegli un’altra cartella

# The toast after a fix's command was copied.
setup-copied = Copiato. Eseguilo in un terminale, poi controlla di nuovo.
# Runs one check again. Keep it short.
setup-retry = Controlla di nuovo
# Diagnostics' one button that runs every check again. Keep it short.
setup-check-all = Ricontrolla tutto
# Under a command a fix offers.
setup-run-then-check = Esegui questo comando in un terminale, poi scegli Controlla di nuovo:

# A fact under a check: a version. $version is the version number.
setup-fact-version = Versione { $version }
# A fact under a check: the account a tool is signed in as.
setup-fact-account = Accesso effettuato come { $account }
# One GitLab account in a signed-in row. $user is the login, $host the host such as gitlab.com.
setup-fact-host-account = { $user } su { $host }
# A GitLab host glab is signed in to when it didn't say the user. $host is the host.
# Same as English.
setup-fact-host = { $host }
# A GitLab host whose token comes from the environment. $host is the host, $variable the variable's name, such as GITLAB_TOKEN.
setup-fact-host-environment = { $host }, da { $variable }
# The same with the login. $user is the login.
setup-fact-host-account-environment = { $user } su { $host }, da { $variable }

# A size in bytes; $value is a whole number.
setup-bytes-plain = { $value } byte
# A size in a larger unit; $value is a number such as 15 or 1.5, $unit is KB, MB, GB or TB.
# Same as English.
setup-bytes-unit = { $value } { $unit }

# The footer popover's setup line while checks run.
setup-summary-checking = Verifica della configurazione…
# The footer popover's setup line when everything is fine.
setup-summary-ready = Configurato e pronto
# The footer popover's setup line when something deserves a look.
setup-summary-looking = { $count ->
        [one] Pronto, con { $count } elemento da controllare
       *[other] Pronto, con { $count } elementi da controllare
    }
# The footer popover's setup line when no agent works.
setup-summary-not-ready = Nessun agente è ancora pronto

# The popover's heading over the checks.
setup-heading = Configurazione
# Opens Settings → Diagnostics.
setup-open-diagnostics = Apri diagnostica
# Opens Settings.
setup-settings = Impostazioni

# The toast after the diagnostics bundle was copied. $path is where it was saved.
setup-bundle-copied = Pacchetto di diagnostica copiato. Salvato in { $path }.
# Shows the saved bundle in its folder.
setup-show-in-folder = Mostra nella cartella

## The wizard's project dialogs (phase 15 §1.6).

# Its Location row.
setup-location = Posizione
# Where a clone or a new project goes when no folder was chosen and the root isn't known yet.
setup-default-folder = Cartella dei repository di Ensemblr
# Picks another folder. Keep it short.
setup-browse = Sfoglia
# The clone dialog's confirm button. Keep it short.
setup-clone = Clona repository
# Its confirm button while the clone runs. Keep it short.
setup-cloning = Clonazione…
# The clone dialog closed while its clone runs.
setup-clone-goes-on = Clonazione in corso. Il primo spazio di lavoro si aprirà al termine.
# Create project closed while the Project is made.
setup-create-goes-on = Creazione del progetto in corso. Il primo spazio di lavoro si aprirà quando il progetto sarà pronto.
# Recent repos while the daemon is away.
setup-recent-offline = I tuoi repository compariranno qui quando Ensemblr si sarà riconnesso.
# The row that clones what was typed. $repository is the text typed.
setup-clone-typed = Clona { $repository }
# The pill of a private repository. Keep it short.
setup-private = Privato

# Quick start's title.
setup-quick-start-title = Crea progetto
# Quick start's one line.
setup-quick-start-note = Crea una cartella locale e inizializza un nuovo repository git.
# Its name field's label.
setup-name = Nome del progetto
# The name field's placeholder.
# Same as English.
setup-name-placeholder = my-new-project
# Its parent folder row.
setup-parent = Cartella padre
# The Environment picker's tooltip in the flows that add a Project.
setup-environment-tip = Scegli il computer su cui creare il progetto
# Quick start's line when asking `gh` for the owners failed. $why is the reason `gh` gave.
setup-kept-local = Rimane su questo computer: { $why }
# Its confirm button. Keep it short.
setup-create = Crea
# The Create button while the repository is made. Keep it short.
setup-creating = Creazione…
# Why an organization can't take a new repository: no access. Keep it short.
setup-blocked-no-access = Nessun accesso
# Why an organization can't take a new repository: only owners may. Keep it short.
setup-blocked-owners-only = Solo proprietari
# A GitHub account the user owns, among the owners. $login is the account.
setup-owner-you = { $login } (tu)

# A fact under a forge CLI's check: its git protocol, https or ssh. $protocol is it in capitals.
setup-fact-git-protocol = Protocollo Git { $protocol }

# Same as English.
setup-name-kaneo = Kaneo
setup-passed-kaneo = Collegato
setup-word-kaneo-reconnect = Ricollegamento necessario
setup-word-kaneo-spec-refused = Specifica rifiutata
setup-word-kaneo-unreachable = Non raggiungibile
setup-word-kaneo-key-ambiguous = Chiave ambigua
setup-problem-kaneo-not-connected = Kaneo è facoltativo. Collega un account in Impostazioni › Integrazioni.
setup-problem-kaneo-reconnect = Ricollega l’account Kaneo in Impostazioni › Integrazioni.
setup-problem-kaneo-spec-refused = Questa istanza Kaneo non offre le operazioni API richieste. Supportate dalla v2.29.3.
setup-problem-kaneo-unreachable = Kaneo non è raggiungibile. Controlla l’indirizzo e riprova.
setup-problem-kaneo-key-ambiguous = Più progetti Kaneo hanno la chiave { $key }. Scegli quello che intendi in Impostazioni › { settings-rows-repository } › { settings-pane-issues }.
