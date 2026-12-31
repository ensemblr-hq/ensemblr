## Settings > Diagnostics: the daemon, the agents, this machine, storage and logs.

# Line under the pane's top, beside the Refresh button.
diagnostics-intro = Diagnostica attuale di Concierge, dei suoi harness e di questa macchina.

# Button that reads the diagnostics again; keep it short.
diagnostics-refresh = Aggiorna

# Alert when the diagnostics couldn't be read. { $reason } is why.
diagnostics-read-failed = Impossibile leggere la diagnostica: { $reason }

# Row label: the daemon (the background service) and, in Logs, where its log goes.
diagnostics-row-daemon = Demone

# Row label: a version number.
diagnostics-row-version = Versione

# Row label: how long the daemon has run.
diagnostics-row-running-for = In esecuzione da

# Row label: the daemon's process.
diagnostics-row-process = Processo

# Row value: the daemon's process id. { $pid } is the number.
# Same as English.
diagnostics-process-pid = pid { $pid }

# Row label: the daemon's socket path.
# Same as English.
diagnostics-row-socket = Socket

# Button that restarts the daemon's service; keep it short.
diagnostics-restart-service = Riavvia servizio

# Button that cancels a restart waiting for working Tasks; keep it short.
diagnostics-cancel = Annulla

# Note above the command that restarts the daemon from a terminal; it ends in a colon because the command follows.
diagnostics-restart-note = Attende che le attività in corso finiscano, come fa questo comando in un terminale:

# Row label: the program a Harness runs.
diagnostics-row-program = Programma

# Row label: whether a Harness is signed in.
diagnostics-row-signed-in = Accesso effettuato

# Row label: a sign-in the daemon started.
diagnostics-row-sign-in = Accesso

# Status word when Claude Code isn't found; one or two words.
diagnostics-not-found = Non trovato

# Reason under "Not found" for Claude Code. "claude" is the program's name.
diagnostics-not-found-reason = Installa Claude Code o aggiungi claude al PATH.

# Row label: the sandbox that confines Tasks.
# Same as English.
diagnostics-row-sandbox = Sandbox

# Row label: the Wayland layer shell (Linux only).
# Same as English.
diagnostics-row-layer-shell = Layer shell

# Row label: the display server, Wayland or X11 (Linux only).
diagnostics-row-display-server = Server grafico

# Row label for the global hotkey on macOS.
diagnostics-row-hotkey-macos = Scorciatoia globale

# Row label for the global hotkey on Linux: the GlobalShortcuts portal.
diagnostics-row-hotkey-linux = Portale GlobalShortcuts

# Section title: what this computer supports.
diagnostics-section-machine = Questa macchina

# Section title: the login shell's environment.
diagnostics-section-environment = Ambiente

# Line under the Environment title.
diagnostics-environment-line = Tutti gli agenti usano l’ambiente della shell di login. La diagnostica mostra solo il PATH.

# Row value when the daemon found no login shell PATH. PATH is the environment variable's name.
diagnostics-path-none = Il PATH è quello del demone perché non è stato trovato quello della shell di login.

# Section title: where Concierge keeps its data.
diagnostics-section-storage = Archiviazione

# Size line under a storage path when the size couldn't be read.
diagnostics-storage-unmeasured = Impossibile misurare

# Button that opens the folder holding Concierge's data in the file manager.
diagnostics-open-data-folder = Apri cartella dati

# Storage row label: the database.
# Same as English.
diagnostics-storage-database = Database

# Storage row label: the Projects folder.
diagnostics-storage-projects = Progetti

# Storage row label: the Scratch folder.
diagnostics-storage-scratch = Bozze

# Section title: where the logs go.
diagnostics-section-logs = Log

# Tooltip on the button that copies the daemon's log path.
diagnostics-copy-path = Copia percorso

# Where the daemon's log goes when it writes to standard error.
diagnostics-log-stderr = Output di errore del processo che l’ha avviato.

# Where the daemon's log goes before the daemon has answered.
diagnostics-log-pending = Visibile quando il demone risponde.

# Row label: the app's own log.
diagnostics-row-this-app = Questa app

# Where the app's log goes on Linux; it ends in a colon because a command follows.
diagnostics-app-log-journal = Output di errore. Se avvii l’app dal desktop, di solito finisce nel journal della sessione:

# Where the app's log goes on macOS; it ends in a colon because a command follows.
diagnostics-app-log-macos = Output di errore, che macOS non conserva. Per leggerlo, chiudi Concierge e avvialo da un terminale:

# Button that copies the whole diagnostics report to the clipboard.
diagnostics-copy-diagnostics = Copia diagnostica

# Note beside the Copy diagnostics button after a copy.
diagnostics-copied-note = Copiata. Sono esclusi i segreti e le variabili d’ambiente diverse da PATH.

# Note beside the Copy diagnostics button before a copy.
diagnostics-copy-note = Per segnalare un problema. Sono esclusi i segreti e le variabili d’ambiente diverse da PATH.

# Under the Restart button while the service restarts.
diagnostics-restart-asking = Riavvio del servizio…

# Under the Restart button while the daemon waits for working Tasks. { $count } is how many.
diagnostics-restart-waiting = { $count ->
    [one] Riavvio al termine di { $count } attività…
   *[other] Riavvio al termine di { $count } attività…
  }

# Under the Restart button while the daemon restarts.
diagnostics-restart-restarting = Riavvio…

# Under the Restart button when the restart failed. { $message } is why.
diagnostics-restart-failed = Impossibile riavviare il servizio. { $message }

## Status words: one or two words with a coloured dot.

# Status word: the daemon answers.
diagnostics-word-running = In esecuzione

# Status word: the app is connecting to the daemon.
diagnostics-word-connecting = Connessione…

# Status word: the daemon doesn't answer.
diagnostics-word-not-reachable = Irraggiungibile

# Status word: nothing is known yet or the daemon said nothing.
diagnostics-word-unknown = Sconosciuto

# Status word: a Harness isn't installed on this Machine.
diagnostics-word-not-installed = Non installato

# Status word: yes, signed in.
diagnostics-word-yes = Sì

# Status word: no, not signed in.
# Same as English.
diagnostics-word-no = No

# Status word: a sign-in is waiting for the user in the browser.
diagnostics-word-waiting = In attesa

# Status word: a sign-in failed.
diagnostics-word-failed = Non riuscito

# Status word: something works.
diagnostics-word-available = Disponibile

# Status word: something doesn't work here.
diagnostics-word-unavailable = Non disponibile

# Status word: still asking.
diagnostics-word-checking = Verifica

# Status word: the global hotkey is turned off.
diagnostics-word-off = Disattivato

## Status reasons: the sentence under a status word.

# Reason: the version of Claude Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-claude = Precedente a { $oldest }, la versione minima supportata da Concierge. Aggiorna con «claude update» o con il metodo usato per installarlo

# Reason: the version of Codex, Pi or Muse Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-harness = Precedente a { $oldest }, la versione minima supportata da Concierge. Aggiorna con il metodo usato per installarlo

# The same, where the update is offered below. $oldest is the oldest version that works.
diagnostics-too-old-updatable = Precedente a { $oldest }, la versione minima supportata da Concierge

# Reason under "Not installed". { $program } is the program's name, such as codex.
diagnostics-not-installed-reason = Concierge rileva { $program } quando è nel PATH

# Reason under "Yes" for Pi: what signed in means for it.
diagnostics-pi-signed-in = Offre i modelli dei tuoi provider

# Reason under "No": the sign-in button is above; the command follows after the colon.
diagnostics-sign-in-or-run = Accedi qui sotto o esegui questo comando in un terminale:

# Reason when a Harness's program isn't installed. { $program } is its name.
diagnostics-program-missing = { $program } non è installato

# Reason when Claude Code isn't installed. "claude" is the program's name.
diagnostics-claude-missing = claude non è installato

# Reason under "Yes" for Claude Code. { $how } says how it is signed in.
diagnostics-signed-in-with = Con { $how }

# Reason while a sign-in waits. { $target } is the service signed in to.
diagnostics-sign-in-waiting = Accesso a { $target } nel browser

# Reason under the portal's status when its keys can't be changed by the app.
diagnostics-portal-keys = La scorciatoia si cambia nelle impostazioni del desktop

# Reason under "Off". { $switch } is an environment variable's name.
diagnostics-hotkey-off = Disattivato da { $switch }

# Reason when the compositor has no layer shell.
diagnostics-layer-missing = Questo compositor non lo supporta, quindi il pannello rapido si apre come finestra normale

# Reason when the display server is X11, which has no layer shell.
diagnostics-layer-x11 = X11 non lo supporta, quindi il pannello rapido si apre come finestra normale
