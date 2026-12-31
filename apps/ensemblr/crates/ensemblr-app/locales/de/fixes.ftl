## Install and Sign-in fixes: their buttons, the line under them, what a run in progress says and how a failure reads.
# The main button of an Install. Keep it short.
fixes-install = Installieren

# The main button of an install, when the program is there but too old.
fixes-update = Aktualisieren
# The main button of a Sign-in. Keep it short.
fixes-sign-in = Anmelden
# The main button of a Sign-in the user already has. Keep it short.
fixes-sign-in-again = Erneut anmelden
# The button of Claude Code's second way to sign in: an Anthropic Console account.
fixes-use-console = Console-Konto nutzen
# Ends a run. Keep it short.
fixes-stop = Stopp
# Starts a failed run again. Keep it short.
fixes-try-again = Erneut versuchen
# Clears a failed run. Keep it short.
fixes-dismiss = Verwerfen
# Opens the page the code goes to. Keep it short.
fixes-open-page = Seite öffnen
# Under a failure's last lines; a command in a terminal follows.
fixes-run-yourself = Oder führen Sie es in einem Terminal aus:
# Over a code to type on a page; the code follows.
fixes-code-head = Geben Sie diesen Code auf der Seite ein:
# The empty output of a run that printed nothing yet.
fixes-no-output = Noch nichts ausgegeben.
# The account a Harness is signed in as, ahead of its name.
fixes-signed-in-as = Angemeldet als { $account }
# The button of a way that isn't the first. $from names the package manager or the place the daemon uses.
fixes-use-from = { $from } nutzen
# What a run says while it goes on: Git's installer is open in a window.
fixes-working-git-installer = Wartet auf das macOS-Installationsprogramm. Schließen Sie es im geöffneten Fenster ab.
# What an install run says while it goes on.
fixes-working-installing = Installiert…
# What an update of a program that is too old says while it goes on.
fixes-working-updating = Aktualisiert…
# What a sign-in run says before the browser opens.
fixes-working-starting-sign-in = Startet die Anmeldung…
# What a sign-in run says while it waits for the browser.
fixes-working-finish-signing-in = Schließen Sie die Anmeldung in Ihrem Browser ab.
# The same, for a named program. $name is the Harness's name or GitHub.
fixes-working-finish-signing-in-to = Schließen Sie die Anmeldung bei { $name } in Ihrem Browser ab.
# The line under a way's buttons: Git's install opens Apple's installer.
fixes-says-install-git = Öffnet das Apple-Installationsprogramm für die Command Line Tools
# The line under a way's buttons: a forge's CLI through Homebrew. $forge is the forge: github, gitlab or other.
fixes-says-install-forge-homebrew = { $forge ->
    [gitlab] Führt die glab-Formula von Homebrew aus
   *[other] Führt die gh-Formula von Homebrew aus
}
# The line under a way's buttons: a forge's CLI from its releases. $forge is the forge: github, gitlab or other.
fixes-says-install-forge = { $forge ->
    [gitlab] Lädt glab aus den GitLab-Releases und prüft seine Signatur
   *[other] Lädt gh aus den GitHub-Releases und prüft seine Signatur
}
# The line under a way's buttons: a Harness through Homebrew. $cask is the cask's name.
fixes-says-install-harness-homebrew = Führt den Cask { $cask } von Homebrew aus
# The line under a way's buttons: Codex's own installer.
fixes-says-install-codex = Führt das Installationsprogramm von OpenAI von chatgpt.com aus
# What Install does for Muse Code: whose installer it runs, and from where.
fixes-says-install-muse = Führt das Installationsprogramm von Meta von dev.meta.ai aus
# The line under a way's buttons: Claude Code's own installer.
fixes-says-install-claude-code = Führt das Installationsprogramm von Anthropic von claude.ai aus
# The line under a way's buttons: another Harness's own installer. $harness is its name.
fixes-says-install-harness = Führt das Installationsprogramm von { $harness } aus
# The line under a way's buttons: a forge's CLI sign-in. $forge is the forge: github, gitlab or other.
fixes-says-sign-in-forge = { $forge ->
    [gitlab] Öffnet die Anmeldung der GitLab-CLI in Ihrem Browser
   *[other] Öffnet die Anmeldung der GitHub-CLI in Ihrem Browser
}
# The line under a way's buttons: Claude Code's Console sign-in.
fixes-says-sign-in-console = Nutzt ein Anthropic-Console-Konto, kein Abonnement
# The line under a way's buttons: a Harness's sign-in. $harness is its name.
fixes-says-sign-in-harness = Öffnet die Anmeldung von { $harness } in Ihrem Browser
# What Sign in does for Muse Code: a code shows here, and the user enters it on Meta's page.
fixes-says-sign-in-muse = Zeigt einen Code, den Sie auf der Seite von Meta eingeben
# The line over one GitLab host's sign-in command in Setup. $host is the host, such as gitlab.com.
fixes-sign-in-host = Bei { $host } anmelden
# The tooltip of Run in a terminal on a GitLab host's sign-in: glab asks how to sign in there, so Ensemblr never sees the token.
fixes-says-sign-in-terminal = Öffnet ein Terminal, in das die Anmeldung von glab schon eingetippt ist. Dort wählen Sie Browser, Code oder Token.
# Under a GitLab sign-in command while no Workspace is open to run it in.
fixes-terminal-needs-workspace = Kopieren Sie den Befehl und führen Sie ihn in Ihrem eigenen Terminal aus, oder öffnen Sie einen Workspace auf diesem Computer, um ihn hier auszuführen.
