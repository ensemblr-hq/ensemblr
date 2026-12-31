## Setup: each check's name, its pill and problem, its fix buttons, the footer's rollup, and the wizard's two project dialogs (Clone GitHub repo, Create Project).

# A setup check's name, in Setup, Diagnostics and the wizard.
# Same as English.
setup-name-config = config.json
setup-name-store = Stockage d'Ensemblr
setup-name-root = Dossier racine
setup-name-shell = Shell de connexion
setup-name-keyring = Trousseau
# Same as English.
setup-name-git = Git
setup-name-forge-installed = { $forge ->
    [gitlab] CLI GitLab
   *[other] CLI GitHub
}
setup-name-forge-signed-in = { $forge ->
    [gitlab] Connexion GitLab
   *[other] Connexion GitHub
}
# Same as English.
setup-name-linear = Linear

# The name of Ensemblr's built-in test agent, shown where a Harness is named.
setup-harness-fake = Agent de test

# A check's state, as its pill says it. Keep each pill short.
setup-state-pending = Non vérifié
setup-state-running = Vérification
setup-state-passed = Prêt
setup-state-failed = À corriger

# A check's problem in a pill's few words, the same in Setup, Diagnostics and the wizard. Keep each short.
setup-word-config-unparseable = Illisible
setup-word-root = Inutilisable
setup-word-root-shared = Dossier utilisé
setup-word-shell-fallback = PATH par défaut
setup-word-low-disk = Peu d'espace
setup-word-keyring-unavailable = Ne répond pas
setup-word-keyring-fallback = Dans un fichier
setup-word-not-installed = Non installé
setup-word-git-old = Trop ancien pour les worktree
setup-word-too-old = Trop ancienne
setup-word-not-signed-in = Non connecté
setup-word-not-connected = Non connecté
setup-word-linear-reconnect = Reconnexion requise
setup-word-timed-out = Pas de réponse
setup-word-exited = Échec

# A Harness check's problem in a pill's few words. Keep each short.
setup-word-harness-not-executable = Inexécutable
setup-word-harness-version-unreadable = Version inconnue
setup-word-harness-no-models = Aucun modèle

# A Harness that runs on a version older than any Ensemblr was tested with: muted, the same words in Setup, Diagnostics and Settings › Harnesses.
setup-untested = Fonctionne · version non testée

# The tooltip of the small mark beside a Harness whose version is newer than any Ensemblr was tested with. Reassuring: the Harness is Ready.
setup-newer = Cette version est plus récente que celles testées avec Ensemblr. Elle devrait fonctionner normalement, mais il est possible qu'Ensemblr ne prenne pas entièrement en charge certaines nouvelles fonctionnalités.

# A Harness that answered but whose models couldn't be read, under its name in Setup and on the onboarding card.
setup-models-unreadable = Il a répondu, mais Ensemblr n'a pas pu lire ses modèles.
# The pill of that Harness: quiet, as the footer says it. Keep it short.
setup-models-unreadable-state = Modèles illisibles
# What Check again does for it, the line after that sentence.
setup-models-unreadable-next = « Vérifier à nouveau » lui redemande ses modèles.

# The line over a sign-in command for a Workspace on another Environment, whose daemon this computer's Sign in can't reach. $environment is the Environment's name.
setup-run-on = Exécutez ceci sur { $environment } :

# What a check that passed found, when it says nothing else.
setup-passed-config = Lu sans problème.
setup-passed-store = Ouvert.
setup-passed-root = Ensemblr peut garder ses clones et ses espaces de travail ici.
setup-passed-shell = Le PATH de votre shell de connexion atteint tous les agents.
setup-passed-keyring = Les secrets sont conservés dans le trousseau du système.
setup-passed-installed = Installé.
# $forge is the forge the CLI is for: github, gitlab or other.
setup-passed-forge-signed-in = { $forge ->
    [gitlab] Connecté à GitLab.
   *[other] Connecté à github.com.
}
setup-passed-harness = Installé et connecté.
setup-passed-linear = Connecté.

# What a pending check waits for.
setup-pending-later = Arrive dans une version ultérieure.
setup-pending-not-checked = Pas encore vérifié.

# What a check that warns or fails found. $line and $column say where config.json stopped reading.
setup-problem-config-unparseable = config.json est illisible à la ligne { $line }, colonne { $column }. Ensemblr utilise sa dernière copie valide jusqu'à ce qu'il soit corrigé.
# $dirs names the managed folders, such as "repos/ and workspaces/"; $count is how many there are.
setup-problem-root-shared = { $dirs } { $count ->
    [one] contient déjà
   *[other] contiennent déjà
} quelque chose : une autre copie d'Ensemblr utilise peut-être ce dossier.
setup-problem-shell-fallback = Le PATH de votre shell de connexion n'a pas pu être lu : les agents reçoivent celui d'Ensemblr.
# $free is a size such as "1.5 GB".
setup-problem-low-disk = Seulement { $free } libres là où Ensemblr garde son stockage.
setup-problem-keyring-unavailable = Le trousseau du système ne répond pas.
setup-problem-keyring-fallback = Les secrets sont conservés dans le propre fichier d'Ensemblr, comme vous l'avez choisi.
# $version is the installed Git version; $major and $minor the oldest one that works.
setup-problem-git-old = Git { $version } est plus ancien que { $major }.{ $minor } : un worktree enfant ne peut pas fusionner en retour.
setup-problem-git-missing = Git n'est pas installé. Ensemblr en a besoin pour les espaces de travail.
# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-missing = { $forge ->
    [gitlab] La CLI GitLab, glab, n'est pas installée. Les demandes de fusion ne fonctionneront pas sans elle.
   *[other] La CLI GitHub, gh, n'est pas installée. Les pull request ne fonctionneront pas sans elle.
}
# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-signed-out = { $forge ->
    [gitlab] La CLI GitLab n'est pas connectée. Les demandes de fusion ne fonctionneront pas tant qu'elle ne l'est pas.
   *[other] La CLI GitHub n'est pas connectée. Les pull request ne fonctionneront pas tant qu'elle ne l'est pas.
}
# $hosts lists the GitLab hosts a Project needs glab to be signed in to, such as "gitlab.com, git.acme.dev".
setup-problem-glab-signed-out-hosts = La CLI GitLab n'est pas connectée à { $hosts }. Les demandes de fusion y ne fonctionneront pas tant qu'elle ne l'est pas.
# $minimum is the oldest glab version that works, such as 1.122.0.
setup-problem-glab-old = glab est plus ancien que { $minimum }, la première version avec laquelle Ensemblr peut lire qui est connecté. Mettez-le à jour avec Homebrew ou depuis la page d'installation de GitLab.
setup-problem-linear-not-connected = Aucun compte Linear n'est connecté.
setup-problem-linear-reconnect = { $count ->
    [one] { $count } compte Linear doit se reconnecter.
   *[other] { $count } comptes Linear doivent se reconnecter.
}
setup-problem-timed-out = Pas de réponse en 10 secondes.
# $status is the exit status of the check's command.
setup-problem-exited = La commande de la vérification a échoué avec le statut { $status }.
setup-problem-exited-unknown = La vérification n'a pas pu s'exécuter.

# A Harness check's problem, as a sentence.
setup-harness-problem-not-installed = Non installé.
# $path is where Ensemblr looked for the program.
setup-harness-problem-not-executable = { $path } ne peut pas être exécuté.
setup-harness-problem-version-unreadable = Il s'est exécuté mais n'a pas indiqué sa version.
setup-harness-problem-not-signed-in = Non connecté.
setup-harness-problem-no-models = Il ne propose aucun modèle qu'Ensemblr puisse exécuter.
setup-harness-problem-probe-timed-out = Il n'a pas répondu à temps.
setup-harness-problem-untested = La version { $version } n'a pas encore été testée avec Ensemblr.

# A Harness older than Ensemblr can run, under its name. version: the oldest that works.
setup-harness-problem-too-old = Ensemblr a besoin de la version { $version } ou d'une version plus récente.

# The managed folders, named, when there are none.
setup-managed-none = Le dossier
# The managed folders, named, when there are two or more. $rest is the earlier names joined by commas, $last the final name.
setup-managed-list = { $rest } et { $last }

# A fix's button: runs a command the user copies. Keep it short.
setup-fix-run-in-terminal = Exécuter dans un terminal
# Says where a sign-in's terminal opened. $workspace is the Workspace's name.
setup-fix-terminal-started = Ouvrez le dock de « { $workspace } » pour terminer la connexion.
# A fix's button: opens a page of instructions. Keep it short.
setup-fix-open-instructions = Ouvrir les instructions
# A fix's button; $pane is a Settings pane's name. Keep it short.
setup-fix-open-pane = Ouvrir { $pane }
# A fix's button: opens config.json in the editor. Keep it short.
setup-fix-open-config = Ouvrir config.json
# A fix's button: picks a program from disk. Keep it short.
setup-fix-choose-program = Choisir un programme
# A fix's button: picks another root folder. Keep it short.
setup-fix-choose-root = Choisir un autre dossier

# The toast after a fix's command was copied.
setup-copied = Copié. Exécutez-la dans un terminal, puis vérifiez à nouveau.
# Runs one check again. Keep it short.
setup-retry = Vérifier à nouveau
# Diagnostics' one button that runs every check again. Keep it short.
setup-check-all = Tout vérifier à nouveau
# Under a command a fix offers.
setup-run-then-check = Exécutez ceci dans un terminal, puis choisissez « Vérifier à nouveau » :

# A fact under a check: a version. $version is the version number.
# Same as English.
setup-fact-version = Version { $version }
# A fact under a check: the account a tool is signed in as.
setup-fact-account = Connecté en tant que { $account }
# One GitLab account in a signed-in row. $user is the login, $host the host such as gitlab.com.
setup-fact-host-account = { $user } sur { $host }
# A GitLab host glab is signed in to when it didn't say the user. $host is the host.
setup-fact-host = { $host }
# A GitLab host whose token comes from the environment. $host is the host, $variable the variable's name, such as GITLAB_TOKEN.
setup-fact-host-environment = { $host }, depuis { $variable }
# The same with the login. $user is the login.
setup-fact-host-account-environment = { $user } sur { $host }, depuis { $variable }

# A size in bytes; $value is a whole number.
setup-bytes-plain = { $value } octets
# A size in a larger unit; $value is a number such as 15 or 1.5, $unit is KB, MB, GB or TB.
# Same as English.
setup-bytes-unit = { $value } { $unit }

# The footer popover's setup line while checks run.
setup-summary-checking = Vérification de la configuration…
# The footer popover's setup line when everything is fine.
setup-summary-ready = Configuré et prêt
# The footer popover's setup line when something deserves a look.
setup-summary-looking = { $count ->
    [one] Prêt, avec { $count } point à examiner
   *[other] Prêt, avec { $count } points à examiner
}
# The footer popover's setup line when no agent works.
setup-summary-not-ready = Aucun agent n'est encore prêt

# The popover's heading over the checks.
setup-heading = Configuration
# Opens Settings → Diagnostics.
setup-open-diagnostics = Ouvrir les diagnostics
# Opens Settings.
setup-settings = Réglages

# The toast after the diagnostics bundle was copied. $path is where it was saved.
setup-bundle-copied = Lot de diagnostics copié. Enregistré dans { $path }.
# Shows the saved bundle in its folder.
setup-show-in-folder = Afficher dans le dossier

## The wizard's project dialogs (phase 15 §1.6).

# Its Location row.
setup-location = Emplacement
# Where a clone or a new project goes when no folder was chosen and the root isn't known yet.
setup-default-folder = Le dossier repos d'Ensemblr
# Picks another folder. Keep it short.
setup-browse = Parcourir
# The clone dialog's confirm button. Keep it short.
setup-clone = Cloner le dépôt
# Its confirm button while the clone runs. Keep it short.
setup-cloning = Clonage…
# The clone dialog closed while its clone runs.
setup-clone-goes-on = Clonage en cours. Son premier espace de travail s'ouvrira à la fin du clonage.
# Create project closed while the Project is made.
setup-create-goes-on = Création du projet en cours. Son premier espace de travail s'ouvrira quand il sera prêt.
# Recent repos while the daemon is away.
setup-recent-offline = Vos dépôts s'afficheront ici dès qu'Ensemblr se reconnectera.
# The row that clones what was typed. $repository is the text typed.
setup-clone-typed = Cloner { $repository }
# The pill of a private repository. Keep it short.
setup-private = Privé

# Quick start's title.
setup-quick-start-title = Créer un projet
# Quick start's one line.
setup-quick-start-note = Crée un dossier local et initialise un nouveau dépôt git.
# Its name field's label.
setup-name = Nom du projet
# The name field's placeholder.
setup-name-placeholder = mon-nouveau-projet
# Its parent folder row.
setup-parent = Dossier parent
# The Environment picker's tooltip in the flows that add a Project.
setup-environment-tip = Choisissez l'ordinateur sur lequel le projet est créé
# Quick start's line when asking `gh` for the owners failed. $why is the reason `gh` gave.
setup-kept-local = Reste sur cet ordinateur : { $why }
# Its confirm button. Keep it short.
setup-create = Créer
# The Create button while the repository is made. Keep it short.
setup-creating = Création…
# Why an organization can't take a new repository: no access. Keep it short.
setup-blocked-no-access = Aucun accès
# Why an organization can't take a new repository: only owners may. Keep it short.
setup-blocked-owners-only = Propriétaires uniquement
# A GitHub account the user owns, among the owners. $login is the account.
setup-owner-you = { $login } (vous)

# A fact under a forge CLI's check: its git protocol, https or ssh. $protocol is it in capitals.
setup-fact-git-protocol = Protocole Git { $protocol }

# Same as English.
setup-name-kaneo = Kaneo
setup-passed-kaneo = Connecté
setup-word-kaneo-reconnect = Reconnexion requise
setup-word-kaneo-spec-refused = Spécification refusée
setup-word-kaneo-unreachable = Inaccessible
setup-word-kaneo-key-ambiguous = Clé ambiguë
setup-problem-kaneo-not-connected = Kaneo est facultatif. Connectez un compte dans Réglages › Intégrations.
setup-problem-kaneo-reconnect = Reconnectez le compte Kaneo dans Réglages › Intégrations.
setup-problem-kaneo-spec-refused = Cette instance Kaneo ne fournit pas les opérations API requises. Prises en charge depuis v2.29.3.
setup-problem-kaneo-unreachable = Kaneo est inaccessible. Vérifiez l’adresse et réessayez.
setup-problem-kaneo-key-ambiguous = Plusieurs projets Kaneo ont la clé { $key }. Choisissez celui que vous voulez dans Réglages › { settings-rows-repository } › { settings-pane-issues }.
