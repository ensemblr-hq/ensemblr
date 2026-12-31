## Install and Sign-in fixes: their buttons, the line under them, what a run in progress says and how a failure reads.

# The main button of an Install. Keep it short.
fixes-install = Installer

# The main button of an install, when the program is there but too old.
fixes-update = Mettre à jour
# The main button of a Sign-in. Keep it short.
fixes-sign-in = Se connecter
# The main button of a Sign-in the user already has. Keep it short.
fixes-sign-in-again = Se reconnecter
# The button of Claude Code's second way to sign in: an Anthropic Console account.
fixes-use-console = Utiliser un compte Console
# Ends a run. Keep it short.
fixes-stop = Arrêter
# Starts a failed run again. Keep it short.
fixes-try-again = Réessayer
# Clears a failed run. Keep it short.
fixes-dismiss = Ignorer
# Opens the page the code goes to. Keep it short.
fixes-open-page = Ouvrir la page
# Under a failure's last lines; a command in a terminal follows.
fixes-run-yourself = Ou exécutez-la dans un terminal :
# Over a code to type on a page; the code follows.
fixes-code-head = Saisissez ce code sur la page :
# The empty output of a run that printed nothing yet.
fixes-no-output = Rien d'affiché pour l'instant.
# The account a Harness is signed in as, ahead of its name.
fixes-signed-in-as = Connecté en tant que { $account }

# The button of a way that isn't the first. $from names the package manager or the place the daemon uses.
fixes-use-from = Utiliser { $from }

# What a run says while it goes on: Git's installer is open in a window.
fixes-working-git-installer = En attente de l'installateur macOS. Terminez-le dans la fenêtre ouverte.
# What an install run says while it goes on.
fixes-working-installing = Installation…
# What an update of a program that is too old says while it goes on.
fixes-working-updating = Mise à jour…
# What a sign-in run says before the browser opens.
fixes-working-starting-sign-in = Démarrage de la connexion…
# What a sign-in run says while it waits for the browser.
fixes-working-finish-signing-in = Terminez la connexion dans votre navigateur.
# The same, for a named program. $name is the Harness's name or GitHub.
fixes-working-finish-signing-in-to = Terminez la connexion à { $name } dans votre navigateur.

# The line under a way's buttons: Git's install opens Apple's installer.
fixes-says-install-git = Ouvre l'installateur d'Apple pour les Command Line Tools
# The line under a way's buttons: a forge's CLI through Homebrew. $forge is the forge: github, gitlab or other.
fixes-says-install-forge-homebrew = { $forge ->
    [gitlab] Exécute la formule glab de Homebrew
   *[other] Exécute la formule gh de Homebrew
}
# The line under a way's buttons: a forge's CLI from its releases. $forge is the forge: github, gitlab or other.
fixes-says-install-forge = { $forge ->
    [gitlab] Télécharge glab depuis les versions de GitLab et vérifie sa signature
   *[other] Télécharge gh depuis les versions de GitHub et vérifie sa signature
}
# The line under a way's buttons: a Harness through Homebrew. $cask is the cask's name.
fixes-says-install-harness-homebrew = Exécute le cask { $cask } de Homebrew
# The line under a way's buttons: Codex's own installer.
fixes-says-install-codex = Exécute l'installateur d'OpenAI depuis chatgpt.com
# What Install does for Muse Code: whose installer it runs, and from where.
fixes-says-install-muse = Exécute l'installateur de Meta depuis dev.meta.ai
# The line under a way's buttons: Claude Code's own installer.
fixes-says-install-claude-code = Exécute l'installateur d'Anthropic depuis claude.ai
# The line under a way's buttons: another Harness's own installer. $harness is its name.
fixes-says-install-harness = Exécute l'installateur de { $harness }
# The line under a way's buttons: a forge's CLI sign-in. $forge is the forge: github, gitlab or other.
fixes-says-sign-in-forge = { $forge ->
    [gitlab] Ouvre la connexion de la CLI GitLab dans votre navigateur
   *[other] Ouvre la connexion de la CLI GitHub dans votre navigateur
}
# The line under a way's buttons: Claude Code's Console sign-in.
fixes-says-sign-in-console = Utilise un compte Anthropic Console, pas un abonnement
# The line under a way's buttons: a Harness's sign-in. $harness is its name.
fixes-says-sign-in-harness = Ouvre la connexion de { $harness } dans votre navigateur
# What Sign in does for Muse Code: a code shows here, and the user enters it on Meta's page.
fixes-says-sign-in-muse = Affiche un code à saisir sur la page de Meta
# The line over one GitLab host's sign-in command in Setup. $host is the host, such as gitlab.com.
fixes-sign-in-host = Se connecter à { $host }
# The tooltip of Run in a terminal on a GitLab host's sign-in: glab asks how to sign in there, so Ensemblr never sees the token.
fixes-says-sign-in-terminal = Ouvre un terminal où la connexion de glab est déjà saisie. Vous y choisissez le navigateur, un code ou un jeton.
# Under a GitLab sign-in command while no Workspace is open to run it in.
fixes-terminal-needs-workspace = Copiez la commande et exécutez-la dans votre propre terminal, ou ouvrez un espace de travail sur cet ordinateur pour l'exécuter ici.
