## Install and Sign-in fixes: their buttons, the line under them, what a run in progress says and how a failure reads.

# The main button of an Install. Keep it short.
fixes-install = Installa

# The main button of an install, when the program is there but too old.
fixes-update = Aggiorna
# The main button of a Sign-in. Keep it short.
fixes-sign-in = Accedi
# The main button of a Sign-in the user already has. Keep it short.
fixes-sign-in-again = Accedi di nuovo
# The button of Claude Code's second way to sign in: an Anthropic Console account.
fixes-use-console = Usa un account Console
# Ends a run. Keep it short.
fixes-stop = Ferma
# Starts a failed run again. Keep it short.
fixes-try-again = Riprova
# Clears a failed run. Keep it short.
fixes-dismiss = Ignora
# Opens the page the code goes to. Keep it short.
fixes-open-page = Apri pagina
# Under a failure's last lines; a command in a terminal follows.
fixes-run-yourself = Oppure eseguilo in un terminale:
# Over a code to type on a page; the code follows.
fixes-code-head = Inserisci questo codice nella pagina:
# The empty output of a run that printed nothing yet.
fixes-no-output = Ancora nessun output.
# The account a Harness is signed in as. $account is its name.
fixes-signed-in-as = Accesso come { $account }

# The button of a way that isn't the first. $from names the package manager or the place the daemon uses.
fixes-use-from = Usa { $from }

# What a run says while it goes on: Git's installer is open in a window.
fixes-working-git-installer = In attesa del programma di installazione di macOS. Completa l’installazione nella finestra aperta.
# What an install run says while it goes on.
fixes-working-installing = Installazione in corso…
# What an update of a program that is too old says while it goes on.
fixes-working-updating = Aggiornamento in corso…
# What a sign-in run says before the browser opens.
fixes-working-starting-sign-in = Avvio dell’accesso…
# What a sign-in run says while it waits for the browser.
fixes-working-finish-signing-in = Completa l’accesso nel browser.
# The same, for a named program. $name is the Harness's name or GitHub.
fixes-working-finish-signing-in-to = Completa l’accesso a { $name } nel browser.

# The line under a way's buttons: Git's install opens Apple's installer.
fixes-says-install-git = Apre il programma di installazione dei Command Line Tools di Apple
# The line under a way's buttons: a forge's CLI through Homebrew. $forge is the forge: github, gitlab or other.
fixes-says-install-forge-homebrew = { $forge ->
    [gitlab] Esegue la formula glab di Homebrew
   *[other] Esegue la formula gh di Homebrew
}
# The line under a way's buttons: a forge's CLI from its releases. $forge is the forge: github, gitlab or other.
fixes-says-install-forge = { $forge ->
    [gitlab] Scarica glab dalle release di GitLab e ne verifica la firma
   *[other] Scarica gh dalle release di GitHub e ne verifica la firma
}
# The line under a way's buttons: a Harness through Homebrew. $cask is the cask's name.
fixes-says-install-harness-homebrew = Esegue il cask { $cask } di Homebrew
# The line under a way's buttons: Codex's own installer.
fixes-says-install-codex = Esegue il programma di installazione di OpenAI da chatgpt.com
# What Install does for Muse Code: whose installer it runs, and from where.
fixes-says-install-muse = Esegue il programma di installazione di Meta da dev.meta.ai
# The line under a way's buttons: Claude Code's own installer.
fixes-says-install-claude-code = Esegue il programma di installazione di Anthropic da claude.ai
# The line under a way's buttons: another Harness's own installer. $harness is its name.
fixes-says-install-harness = Esegue il programma di installazione di { $harness }
# The line under a way's buttons: a forge's CLI sign-in. $forge is the forge: github, gitlab or other.
fixes-says-sign-in-forge = { $forge ->
    [gitlab] Apre nel browser la pagina di accesso della CLI di GitLab
   *[other] Apre nel browser la pagina di accesso della CLI di GitHub
}
# The line under a way's buttons: Claude Code's Console sign-in.
fixes-says-sign-in-console = Usa un account Anthropic Console invece di un abbonamento
# The line under a way's buttons: a Harness's sign-in. $harness is its name.
fixes-says-sign-in-harness = Apre nel browser la pagina di accesso di { $harness }
# What Sign in does for Muse Code: a code shows here, and the user enters it on Meta's page.
fixes-says-sign-in-muse = Mostra un codice da inserire nella pagina di Meta
# The line over one GitLab host's sign-in command in Setup. $host is the host, such as gitlab.com.
fixes-sign-in-host = Accedi a { $host }
# The tooltip of Run in a terminal on a GitLab host's sign-in: glab asks how to sign in there, so Ensemblr never sees the token.
fixes-says-sign-in-terminal = Apre un terminale con l’accesso di glab già digitato. Lì scegli il browser, un codice o un token.
# Under a GitLab sign-in command while no Workspace is open to run it in.
fixes-terminal-needs-workspace = Copia il comando ed eseguilo nel tuo terminale, oppure apri uno spazio di lavoro su questo computer per eseguirlo qui.
