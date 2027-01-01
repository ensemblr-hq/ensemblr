## Setup: the cards for Claude Code, Codex and Muse Code, installing and signing in, and Computer use's prompt and overlay.

# Status on a harness card: found, but Concierge has to restart to check it.
setup-status-found = Trouvé

# Status on a harness card.
setup-status-not-installed = Non installé

# Setup status: the program is there, but too old to run a Task.
setup-status-too-old = Trop ancienne

# Status on a harness card.
setup-status-not-signed-in = Non connecté

# Status on a harness card.
setup-status-signed-in = Connecté

# Status on a harness card when the check couldn't tell.
setup-status-unknown = Inconnu

# Detail under the Found status.
setup-detail-checks-after-restart = Vérifié après le redémarrage de Concierge

# Detail on a harness card. $version is a version number such as 2.1.296.
# Same as English.
setup-detail-version = Version { $version }

# The version of a program too old to run a Task, and the oldest one that can.
setup-detail-too-old = Version { $version }. Concierge a besoin de la version { $oldest } ou d’une version plus récente.

# Shown while an install runs. $harness is Claude Code, Codex or Muse Code.
setup-fix-installing = Installation de { $harness }…

# Shown while an install brings a program that is too old up to date. $harness is Claude Code, Codex or Muse Code.
setup-fix-updating = Mise à jour de { $harness }…

# Shown while signing in happens in the browser.
setup-fix-finish-signing-in = Terminez la connexion dans votre navigateur.

# Shown for a moment while a sign-in with a code asks for that code.
setup-fix-getting-code = Récupération d’un code de connexion…

# Over the one-time code of a sign-in. The page opens with the button under it.
setup-fix-enter-code = Saisissez ce code sur la page :

# Button that opens the page that takes the code, in the browser.
setup-fix-open-page = Ouvrir la page

# Headline when an install failed.
setup-fix-install-failed = L’installation ne s’est pas terminée.

# Primary install button.
setup-fix-install = Installer

# Primary install button when the program is there but too old.
setup-fix-update = Mettre à jour

# Second install button. It says only how it differs from the first.
setup-fix-use-homebrew = Utiliser Homebrew

# Button, second choice beside Update for a Muse Code that Homebrew installed: runs the vendor's installer instead.
setup-fix-use-meta-installer = Utiliser l’installateur de Meta

# The same button for a Codex that Homebrew installed.
setup-fix-use-openai-installer = Utiliser l’installateur d’OpenAI

# Under Claude Code's install button: whose installer runs and where it comes from.
setup-fix-says-install-claude-code = Exécute l’installateur d’Anthropic depuis claude.ai

# Under Codex's install button.
setup-fix-says-install-codex = Exécute l’installateur d’OpenAI depuis chatgpt.com

# Under Muse Code's install button.
setup-fix-says-install-muse = Exécute l’installateur de Meta depuis dev.meta.ai

# Tooltip of the Homebrew button. $cask is the cask it installs.
setup-fix-says-install-homebrew = Exécute le cask { $cask } de Homebrew

# Under a sign-in button. $harness is Claude Code or Codex.
setup-fix-says-sign-in-harness = Ouvre la connexion de { $harness } dans votre navigateur

# Under Muse Code's sign-in button.
setup-fix-says-sign-in-muse = Affiche un code à saisir sur la page de Meta

# Where no install button is offered. $harness is Claude Code, Codex or Muse Code.
setup-fix-guide = Il existe plusieurs façons d’installer { $harness }. Suivez le guide, et Concierge reprend dès l’installation faite.

# The same when the program is there but too old. $harness is its name.
setup-fix-guide-update = Mettez { $harness } à jour comme vous l’avez installé. Le guide présente les méthodes, et Concierge continue une fois la mise à jour faite.

# Button that opens the setup guide in the browser.
setup-fix-open-guide = Ouvrir le guide de configuration

# Primary sign-in button.
setup-fix-sign-in = Se connecter

# Second sign-in button for Claude Code.
setup-fix-use-console = Utiliser un compte Console

# Tooltip on that button.
setup-fix-use-console-tip = Utilise un compte Anthropic Console, pas un abonnement

# Headline when signing in failed.
setup-fix-sign-in-failed = La connexion ne s’est pas terminée. Réessayez.

# Button that stops a running install.
setup-fix-stop = Arrêter

# Button that cancels a running sign-in.
setup-fix-cancel = Annuler

# Button that closes the output of a run.
setup-fix-hide-details = Masquer les détails

# Button that opens the output of a run.
setup-fix-show-details = Afficher les détails

# Under a sign-in that runs in the browser. The command shows below it.
setup-fix-browser-didnt-open = Le navigateur ne s’est pas ouvert ? Lancez plutôt ceci dans un terminal :

# Over the command of a failed run.
setup-fix-or-run-in-terminal = Ou lancez-la dans un terminal :

# Shown in an output box with no lines.
setup-fix-nothing-printed = Rien d’affiché pour l’instant.

# The keys that stop Computer use on Linux, before the desktop names its own. Shown inside a sentence.
setup-kill-switch-default-linux = Ctrl+Alt+Maj+Échap, sauf si vous l’avez changé

# The keys that stop Computer use on macOS. Shown inside a sentence.
setup-kill-switch-default-macos = Control-Option-Maj-Échap

# Title of the Computer use consent prompt. $agent is Claude or Codex.
setup-computer-use-question = Laisser { $agent } utiliser votre ordinateur ?

# Body of the consent prompt. $title is the Task's title, $agent is Claude or Codex.
setup-computer-use-body = « { $title } » demande l’utilisation de l’ordinateur. Jusqu’à la fin de ce tour, { $agent } voit votre écran, déplace le pointeur, clique et saisit du texte dans vos apps.

# The overlay's line while Computer use runs. $agent is Claude or Codex, $title the Task's title.
setup-computer-use-overlay-line = { $agent } utilise votre ordinateur pour « { $title } »

# Under the consent prompt. $kill_switch names the keys that stop it.
setup-computer-use-bar-note = Une barre reste visible en haut de l’écran. Pour reprendre la main, cliquez sur « Arrêter » ou utilisez { $kill_switch }.

# Button on the consent prompt.
setup-computer-use-deny = Ne pas autoriser

# Button on the consent prompt.
setup-computer-use-allow = Autoriser pour ce tour

# Hint on the overlay. $kill_switch names the keys that stop it.
setup-computer-use-overlay-hint = Arrêter y met fin, tout comme { $kill_switch }.

# Button on the overlay that stops Computer use. Keep it short.
setup-computer-use-stop = Arrêter
