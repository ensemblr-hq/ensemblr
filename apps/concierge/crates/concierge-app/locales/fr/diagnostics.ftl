## Settings > Diagnostics: the daemon, the agents, this machine, storage and logs.

# Line under the pane's top, beside the Refresh button.
diagnostics-intro = Ce que Concierge, ses harnais et cette machine signalent à l’instant.

# Button that reads the diagnostics again; keep it short.
diagnostics-refresh = Actualiser

# Alert when the diagnostics couldn't be read. { $reason } is why.
diagnostics-read-failed = Impossible de lire le diagnostic : { $reason }

# Row label: the daemon (the background service) and, in Logs, where its log goes.
diagnostics-row-daemon = Démon

# Row label: a version number.
# Same as English.
diagnostics-row-version = Version

# Row label: how long the daemon has run.
diagnostics-row-running-for = En marche depuis

# Row label: the daemon's process.
diagnostics-row-process = Processus

# Row value: the daemon's process id. { $pid } is the number.
# Same as English.
diagnostics-process-pid = pid { $pid }

# Row label: the daemon's socket path.
# Same as English.
diagnostics-row-socket = Socket

# Button that restarts the daemon's service; keep it short.
diagnostics-restart-service = Redémarrer le service

# Button that cancels a restart waiting for working Tasks; keep it short.
diagnostics-cancel = Annuler

# Note above the command that restarts the daemon from a terminal; it ends in a colon because the command follows.
diagnostics-restart-note = Attend la fin des tâches en cours, comme ici dans un terminal :

# Row label: the program a Harness runs.
diagnostics-row-program = Programme

# Row label: whether a Harness is signed in.
diagnostics-row-signed-in = Connecté

# Row label: a sign-in the daemon started.
diagnostics-row-sign-in = Connexion

# Status word when Claude Code isn't found; one or two words.
diagnostics-not-found = Introuvable

# Reason under "Not found" for Claude Code. "claude" is the program's name.
diagnostics-not-found-reason = Installez Claude Code, ou ajoutez claude à votre PATH.

# Row label: the sandbox that confines Tasks.
diagnostics-row-sandbox = Bac à sable

# Row label: the Wayland layer shell (Linux only).
# Same as English.
diagnostics-row-layer-shell = Layer shell

# Row label: the display server, Wayland or X11 (Linux only).
diagnostics-row-display-server = Serveur d’affichage

# Row label for the global hotkey on macOS.
diagnostics-row-hotkey-macos = Raccourci global

# Row label for the global hotkey on Linux: the GlobalShortcuts portal.
diagnostics-row-hotkey-linux = Portail GlobalShortcuts

# Section title: what this computer supports.
diagnostics-section-machine = Cette machine

# Section title: the login shell's environment.
diagnostics-section-environment = Environnement

# Line under the Environment title.
diagnostics-environment-line = Chaque agent s’exécute avec l’environnement de votre shell de connexion. Le diagnostic n’en montre que le PATH.

# Row value when the daemon found no login shell PATH. PATH is the environment variable's name.
diagnostics-path-none = Celui du démon : il n’a trouvé aucun PATH de shell de connexion.

# Section title: where Concierge keeps its data.
diagnostics-section-storage = Stockage

# Size line under a storage path when the size couldn't be read.
diagnostics-storage-unmeasured = Mesure impossible

# Button that opens the folder holding Concierge's data in the file manager.
diagnostics-open-data-folder = Ouvrir le dossier de données

# Storage row label: the database.
diagnostics-storage-database = Base de données

# Storage row label: the Projects folder.
diagnostics-storage-projects = Projets

# Storage row label: the Scratch folder.
diagnostics-storage-scratch = Brouillon

# Section title: where the logs go.
diagnostics-section-logs = Journaux

# Tooltip on the button that copies the daemon's log path.
diagnostics-copy-path = Copier le chemin

# Where the daemon's log goes when it writes to standard error.
diagnostics-log-stderr = Erreur standard de celui qui l’a lancé.

# Where the daemon's log goes before the daemon has answered.
diagnostics-log-pending = Affiché dès que le démon répond.

# Row label: the app's own log.
diagnostics-row-this-app = Cette app

# Where the app's log goes on Linux; it ends in a colon because a command follows.
diagnostics-app-log-journal = Erreur standard. Lancée depuis le bureau, elle atterrit en général dans le journal de votre session :

# Where the app's log goes on macOS; it ends in a colon because a command follows.
diagnostics-app-log-macos = Erreur standard, que macOS ne conserve pas. Pour la lire, quittez Concierge et lancez-le depuis un terminal :

# Button that copies the whole diagnostics report to the clipboard.
diagnostics-copy-diagnostics = Copier le diagnostic

# Note beside the Copy diagnostics button after a copy.
diagnostics-copied-note = Copié. Les secrets et les valeurs d’environnement autres que PATH sont omis.

# Note beside the Copy diagnostics button before a copy.
diagnostics-copy-note = Pour un rapport de bug. Les secrets et les valeurs d’environnement autres que PATH sont omis.

# Under the Restart button while the service restarts.
diagnostics-restart-asking = Redémarrage du service…

# Under the Restart button while the daemon waits for working Tasks. { $count } is how many.
diagnostics-restart-waiting = { $count ->
    [one] Redémarrage dès que { $count } tâche est terminée…
   *[other] Redémarrage dès que { $count } tâches sont terminées…
  }

# Under the Restart button while the daemon restarts.
diagnostics-restart-restarting = Redémarrage…

# Under the Restart button when the restart failed. { $message } is why.
diagnostics-restart-failed = Impossible de redémarrer le service. { $message }

## Status words: one or two words with a coloured dot.

# Status word: the daemon answers.
diagnostics-word-running = En marche

# Status word: the app is connecting to the daemon.
diagnostics-word-connecting = Connexion

# Status word: the daemon doesn't answer.
diagnostics-word-not-reachable = Injoignable

# Status word: nothing is known yet or the daemon said nothing.
diagnostics-word-unknown = Inconnu

# Status word: a Harness isn't installed on this Machine.
diagnostics-word-not-installed = Non installé

# Status word: yes, signed in.
diagnostics-word-yes = Oui

# Status word: no, not signed in.
diagnostics-word-no = Non

# Status word: a sign-in is waiting for the user in the browser.
diagnostics-word-waiting = En attente

# Status word: a sign-in failed.
diagnostics-word-failed = Échec

# Status word: something works.
diagnostics-word-available = Disponible

# Status word: something doesn't work here.
diagnostics-word-unavailable = Indisponible

# Status word: still asking.
diagnostics-word-checking = Vérification

# Status word: the global hotkey is turned off.
diagnostics-word-off = Désactivé

## Status reasons: the sentence under a status word.

# Reason: the version of Claude Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-claude = Antérieure à { $oldest }, la plus ancienne version que Concierge prend en charge. Mettez-la à jour avec « claude update », ou comme vous l’avez installée

# Reason: the version of Codex, Pi or Muse Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-harness = Antérieure à { $oldest }, la plus ancienne version que Concierge prend en charge. Mettez-la à jour comme vous l’avez installée

# The same, where the update is offered below. $oldest is the oldest version that works.
diagnostics-too-old-updatable = Antérieure à { $oldest }, la plus ancienne version que Concierge prend en charge

# Reason under "Not installed". { $program } is the program's name, such as codex.
diagnostics-not-installed-reason = Concierge détecte { $program } dès qu’il est dans votre PATH

# Reason under "Yes" for Pi: what signed in means for it.
diagnostics-pi-signed-in = Il propose les modèles de vos fournisseurs

# Reason under "No": the sign-in button is above; the command follows after the colon.
diagnostics-sign-in-or-run = Connectez-vous ci-dessous, ou lancez ceci dans un terminal :

# Reason when a Harness's program isn't installed. { $program } is its name.
diagnostics-program-missing = { $program } n’est pas installé

# Reason when Claude Code isn't installed. "claude" is the program's name.
diagnostics-claude-missing = claude n’est pas installé

# Reason under "Yes" for Claude Code. { $how } says how it is signed in.
diagnostics-signed-in-with = Avec { $how }

# Reason while a sign-in waits. { $target } is the service signed in to.
diagnostics-sign-in-waiting = Connexion à { $target } dans le navigateur

# Reason under the portal's status when its keys can't be changed by the app.
diagnostics-portal-keys = Ses touches se changent dans les réglages du bureau

# Reason under "Off". { $switch } is an environment variable's name.
diagnostics-hotkey-off = Désactivé par { $switch }

# Reason when the compositor has no layer shell.
diagnostics-layer-missing = Ce compositeur n’en a pas : le panneau rapide est donc une fenêtre normale

# Reason when the display server is X11, which has no layer shell.
diagnostics-layer-x11 = X11 n’en a pas : le panneau rapide est donc une fenêtre normale
