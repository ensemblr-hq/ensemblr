## Setup: the cards for Claude Code, Codex and Muse Code, installing and signing in, and Computer use's prompt and overlay.

# Status on a harness card: found, but Concierge has to restart to check it.
setup-status-found = Gefunden

# Status on a harness card.
setup-status-not-installed = Nicht installiert

# Setup status: the program is there, but too old to run a Task.
setup-status-too-old = Zu alt

# Status on a harness card.
setup-status-not-signed-in = Nicht angemeldet

# Status on a harness card.
setup-status-signed-in = Angemeldet

# Status on a harness card when the check couldn't tell.
setup-status-unknown = Unbekannt

# Detail under the Found status.
setup-detail-checks-after-restart = Wird nach dem Neustart von Concierge geprüft

# Detail on a harness card. $version is a version number such as 2.1.296.
# Same as English.
setup-detail-version = Version { $version }

# The version of a program too old to run a Task, and the oldest one that can.
setup-detail-too-old = Version { $version }. Concierge braucht { $oldest } oder neuer.

# Shown while an install runs. $harness is Claude Code, Codex or Muse Code.
setup-fix-installing = { $harness } wird installiert…

# Shown while an install brings a program that is too old up to date. $harness is Claude Code, Codex or Muse Code.
setup-fix-updating = { $harness } wird aktualisiert…

# Shown while signing in happens in the browser.
setup-fix-finish-signing-in = Schließen Sie die Anmeldung im Browser ab.

# Shown for a moment while a sign-in with a code asks for that code.
setup-fix-getting-code = Anmeldecode wird abgerufen…

# Over the one-time code of a sign-in. The page opens with the button under it.
setup-fix-enter-code = Geben Sie diesen Code auf der Seite ein:

# Button that opens the page that takes the code, in the browser.
setup-fix-open-page = Seite öffnen

# Headline when an install failed.
setup-fix-install-failed = Die Installation wurde nicht abgeschlossen.

# Primary install button.
setup-fix-install = Installieren

# Primary install button when the program is there but too old.
setup-fix-update = Aktualisieren

# Second install button. It says only how it differs from the first.
setup-fix-use-homebrew = Homebrew verwenden

# Button, second choice beside Update for a Muse Code that Homebrew installed: runs the vendor's installer instead.
setup-fix-use-meta-installer = Installationsprogramm von Meta verwenden

# The same button for a Codex that Homebrew installed.
setup-fix-use-openai-installer = Installationsprogramm von OpenAI verwenden

# Under Claude Code's install button: whose installer runs and where it comes from.
setup-fix-says-install-claude-code = Führt das Installationsprogramm von Anthropic von claude.ai aus

# Under Codex's install button.
setup-fix-says-install-codex = Führt das Installationsprogramm von OpenAI von chatgpt.com aus

# Under Muse Code's install button.
setup-fix-says-install-muse = Führt das Installationsprogramm von Meta von dev.meta.ai aus

# Tooltip of the Homebrew button. $cask is the cask it installs.
setup-fix-says-install-homebrew = Führt den Cask { $cask } von Homebrew aus

# Under a sign-in button. $harness is Claude Code or Codex.
# The card's heading names the agent already, and with the name here German wraps "Browser" onto a line of its own. The select only keeps the variable, which every language has to take.
setup-fix-says-sign-in-harness = { $harness ->
   *[other] Öffnet die Anmeldung im Browser
}

# Under Muse Code's sign-in button.
setup-fix-says-sign-in-muse = Zeigt einen Code, den Sie auf der Seite von Meta eingeben

# Where no install button is offered. $harness is Claude Code, Codex or Muse Code.
setup-fix-guide = { $harness } lässt sich auf mehreren Wegen installieren. Folgen Sie der Anleitung, danach macht Concierge weiter.

# The same when the program is there but too old. $harness is its name.
setup-fix-guide-update = Aktualisieren Sie { $harness } so, wie Sie es installiert haben. Die Anleitung zeigt die Wege, danach macht Concierge weiter.

# Button that opens the setup guide in the browser.
setup-fix-open-guide = Anleitung öffnen

# Primary sign-in button.
setup-fix-sign-in = Anmelden

# Second sign-in button for Claude Code.
setup-fix-use-console = Console-Konto verwenden

# Tooltip on that button.
setup-fix-use-console-tip = Nutzt ein Anthropic-Console-Konto statt eines Abos

# Headline when signing in failed.
setup-fix-sign-in-failed = Die Anmeldung wurde nicht abgeschlossen. Bitte erneut versuchen.

# Button that stops a running install.
setup-fix-stop = Stoppen

# Button that cancels a running sign-in.
setup-fix-cancel = Abbrechen

# Button that closes the output of a run.
setup-fix-hide-details = Details ausblenden

# Button that opens the output of a run.
setup-fix-show-details = Details anzeigen

# Under a sign-in that runs in the browser. The command shows below it.
setup-fix-browser-didnt-open = Browser nicht geöffnet? Führen Sie stattdessen dies im Terminal aus:

# Over the command of a failed run.
setup-fix-or-run-in-terminal = Oder im Terminal ausführen:

# Shown in an output box with no lines.
setup-fix-nothing-printed = Noch keine Ausgabe.

# The keys that stop Computer use on Linux, before the desktop names its own. Shown inside a sentence.
setup-kill-switch-default-linux = Strg+Alt+Umschalt+Esc, sofern nicht geändert

# The keys that stop Computer use on macOS. Shown inside a sentence.
setup-kill-switch-default-macos = Control-Option-Umschalt-Escape

# Title of the Computer use consent prompt. $agent is Claude or Codex.
setup-computer-use-question = { $agent } Ihren Computer steuern lassen?

# Body of the consent prompt. $title is the Task's title, $agent is Claude or Codex.
setup-computer-use-body = „{ $title }“ möchte die Computersteuerung nutzen. Bis dieser Turn endet, sieht { $agent } Ihren Bildschirm und bewegt den Zeiger, klickt und tippt in Ihren Apps.

# The overlay's line while Computer use runs. $agent is Claude or Codex, $title the Task's title.
setup-computer-use-overlay-line = { $agent } steuert Ihren Computer für „{ $title }“

# Under the consent prompt. $kill_switch names the keys that stop it.
setup-computer-use-bar-note = Die ganze Zeit bleibt oben am Bildschirm eine Leiste stehen. Mit ihrer Stopp-Taste endet die Steuerung, ebenso mit { $kill_switch }.

# Button on the consent prompt.
setup-computer-use-deny = Nicht erlauben

# Button on the consent prompt.
setup-computer-use-allow = Für diesen Turn erlauben

# Hint on the overlay. $kill_switch names the keys that stop it.
setup-computer-use-overlay-hint = Stopp beendet die Steuerung, ebenso { $kill_switch }.

# Button on the overlay that stops Computer use. Keep it short.
setup-computer-use-stop = Stopp
