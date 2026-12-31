## Setup: the cards for Claude Code, Codex and Muse Code, installing and signing in, and Computer use's prompt and overlay.

# Status on a harness card: found, but Concierge has to restart to check it.
setup-status-found = Gefunden

# Status on a harness card.
setup-status-not-installed = Nicht installiert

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

# Shown while an install runs. $harness is Claude Code, Codex or Muse Code.
setup-fix-installing = { $harness } wird installiert…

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

# Second install button. It says only how it differs from the first.
setup-fix-use-homebrew = Homebrew verwenden

# Where no install button is offered. $harness is Claude Code, Codex or Muse Code.
setup-fix-guide = { $harness } lässt sich auf mehreren Wegen installieren. Folgen Sie der Anleitung, danach macht Concierge weiter.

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
