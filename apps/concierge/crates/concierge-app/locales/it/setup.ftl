## Setup: the cards for Claude Code, Codex and Muse Code, installing and signing in, and Computer use's prompt and overlay.

# Status on a harness card: found, but Concierge has to restart to check it.
setup-status-found = Trovato

# Status on a harness card.
setup-status-not-installed = Non installato

# Setup status: the program is there, but too old to run a Task.
setup-status-too-old = Troppo vecchia

# Status on a harness card.
setup-status-not-signed-in = Accesso non effettuato

# Status on a harness card.
setup-status-signed-in = Accesso effettuato

# Status on a harness card when the check couldn't tell.
setup-status-unknown = Sconosciuto

# Detail under the Found status.
setup-detail-checks-after-restart = La verifica avverrà al riavvio di Concierge

# Detail on a harness card. $version is a version number such as 2.1.296.
setup-detail-version = Versione { $version }

# The version of a program too old to run a Task, and the oldest one that can.
setup-detail-too-old = Versione { $version }. Concierge richiede la { $oldest } o successiva.

# Shown while an install runs. $harness is Claude Code, Codex or Muse Code.
setup-fix-installing = Installazione di { $harness }…

# Shown while an install brings a program that is too old up to date. $harness is Claude Code, Codex or Muse Code.
setup-fix-updating = Aggiornamento di { $harness }…

# Shown while signing in happens in the browser.
setup-fix-finish-signing-in = Completa l’accesso nel browser.

# Shown for a moment while a sign-in with a code asks for that code.
setup-fix-getting-code = Recupero del codice di accesso…

# Over the one-time code of a sign-in. The page opens with the button under it.
setup-fix-enter-code = Inserisci questo codice nella pagina:

# Button that opens the page that takes the code, in the browser.
setup-fix-open-page = Apri pagina

# Headline when an install failed.
setup-fix-install-failed = Installazione non completata.

# Primary install button.
setup-fix-install = Installa

# Primary install button when the program is there but too old.
setup-fix-update = Aggiorna

# Second install button. It says only how it differs from the first.
setup-fix-use-homebrew = Usa Homebrew

# Button, second choice beside Update for a Muse Code that Homebrew installed: runs the vendor's installer instead.
setup-fix-use-meta-installer = Usa il programma di installazione di Meta

# The same button for a Codex that Homebrew installed.
setup-fix-use-openai-installer = Usa il programma di installazione di OpenAI

# Under Claude Code's install button: whose installer runs and where it comes from.
setup-fix-says-install-claude-code = Esegue il programma di installazione di Anthropic da claude.ai

# Under Codex's install button.
setup-fix-says-install-codex = Esegue il programma di installazione di OpenAI da chatgpt.com

# Under Muse Code's install button.
setup-fix-says-install-muse = Esegue il programma di installazione di Meta da dev.meta.ai

# Tooltip of the Homebrew button. $cask is the cask it installs.
setup-fix-says-install-homebrew = Esegue il cask { $cask } di Homebrew

# Under a sign-in button. $harness is Claude Code or Codex.
setup-fix-says-sign-in-harness = Apre nel browser la pagina di accesso di { $harness }

# Under Muse Code's sign-in button.
setup-fix-says-sign-in-muse = Mostra un codice da inserire nella pagina di Meta

# Where no install button is offered. $harness is Claude Code, Codex or Muse Code.
setup-fix-guide = Ci sono diversi modi per installare { $harness }. Segui la guida. Al termine dell’installazione, Concierge proseguirà.

# The same when the program is there but too old. $harness is its name.
setup-fix-guide-update = Aggiorna { $harness } con il metodo usato per installarlo. La guida elenca i metodi e Concierge prosegue ad aggiornamento fatto.

# Button that opens the setup guide in the browser.
setup-fix-open-guide = Apri la guida alla configurazione

# Primary sign-in button.
setup-fix-sign-in = Accedi

# Second sign-in button for Claude Code.
setup-fix-use-console = Usa un account Console

# Tooltip on that button.
setup-fix-use-console-tip = Usa un account Anthropic Console al posto di un abbonamento

# Headline when signing in failed.
setup-fix-sign-in-failed = Accesso non completato. Riprova.

# Button that stops a running install.
setup-fix-stop = Interrompi

# Button that cancels a running sign-in.
setup-fix-cancel = Annulla

# Button that closes the output of a run.
setup-fix-hide-details = Nascondi dettagli

# Button that opens the output of a run.
setup-fix-show-details = Mostra dettagli

# Under a sign-in that runs in the browser. The command shows below it.
setup-fix-browser-didnt-open = Il browser non si è aperto? Esegui questo comando in un terminale:

# Over the command of a failed run.
setup-fix-or-run-in-terminal = Oppure eseguilo in un terminale:

# Shown in an output box with no lines.
setup-fix-nothing-printed = Nessun output per ora.

# The keys that stop Computer use on Linux, before the desktop names its own. Shown inside a sentence.
setup-kill-switch-default-linux = Ctrl+Alt+Shift+Esc se non hai cambiato la scorciatoia

# The keys that stop Computer use on macOS. Shown inside a sentence.
# Same as English.
setup-kill-switch-default-macos = Control-Option-Shift-Escape

# Title of the Computer use consent prompt. $agent is Claude or Codex.
setup-computer-use-question = Consentire a { $agent } di usare il computer?

# Body of the consent prompt. $title is the Task's title, $agent is Claude or Codex.
setup-computer-use-body = «{ $title }» richiede l’uso del computer. Fino alla fine del turno, { $agent } può vedere lo schermo, spostare il puntatore, fare clic e digitare nelle app.

# The overlay's line while Computer use runs. $agent is Claude or Codex, $title the Task's title.
setup-computer-use-overlay-line = { $agent } sta usando il computer per «{ $title }»

# Under the consent prompt. $kill_switch names the keys that stop it.
setup-computer-use-bar-note = La barra rimane in alto sullo schermo per tutto il turno. Per interrompere l’uso, seleziona «Interrompi» o premi { $kill_switch }.

# Button on the consent prompt.
setup-computer-use-deny = Nega

# Button on the consent prompt.
setup-computer-use-allow = Consenti per questo turno

# Hint on the overlay. $kill_switch names the keys that stop it.
setup-computer-use-overlay-hint = Per interrompere l’uso, seleziona «Interrompi» o premi { $kill_switch }.

# Button on the overlay that stops Computer use. Keep it short.
setup-computer-use-stop = Interrompi
