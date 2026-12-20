## The shell's words: the title band, History, the empty and error states (phase 7, Builder A).

# The product's name, beside its mark when nothing else is named.
# Same as English.
shell-product = Ensemblr
# What the breadcrumb calls a view that isn't one Workspace. Case: workspace.
shell-view-workspace = Espace de travail
# What the breadcrumb calls a view that isn't one Workspace. Case: board.
shell-view-board = Tableau
# What the breadcrumb calls a view that isn't one Workspace. Case: history.
shell-view-history = Historique
# What the breadcrumb calls a view that isn't one Workspace. Case: linear.
# Same as English.
shell-view-issues = Tickets
# What the breadcrumb calls a view that isn't one Workspace. Case: cutover.
shell-view-cutover = Vérification
# What the breadcrumb calls a view that isn't one Workspace. Case: settings.
shell-view-settings = Réglages
# What the breadcrumb calls a view that isn't one Workspace. Case: onboarding.
shell-view-onboarding = Configuration
# A disabled command's tooltip: what it is, and why it can't run now.
shell-disabled = { $label } : { $reason }
# The Linux title band's menu button.
# Same as English.
shell-main-menu = Menu
# The welcome screen's line under the wordmark, with no Project yet.
shell-welcome-first = Lancez des agents de code côte à côte, chacun dans son propre worktree.
# The line with Projects but no Workspace shown.
shell-welcome-again = Choisissez un espace de travail dans la barre latérale, ou ajoutez un autre projet.
# The failure's action: connect again now.
shell-retry = Réessayer
# The centre when the daemon can't be reached; the app keeps trying.
shell-unreachable = Impossible de joindre le daemon Ensemblr.
# Unreachable next.
shell-unreachable-next = Ensemblr réessaie, en espaçant les tentatives tant que rien ne change.
# The button that copies the path a refusal shows, and what it says once it has.
shell-copy-path = Copier le chemin
# Path copied.
shell-path-copied = Copié.
# Said once a command is copied.
shell-copied = Copié
# The local history couldn't be opened: what the screen says.
shell-history-unreadable = Ensemblr ne peut pas ouvrir son historique local.
# History unreadable next.
shell-history-unreadable-next = Son fichier de base de données est endommagé ou illisible. L'aide à la récupération affiche le fichier : mettez-le de côté, puis réessayez, et Ensemblr repart d'un historique neuf et vide. Vos dépôts et leurs worktree restent tels quels.
# Shows the database file in the file manager.
shell-recovery-help = Aide à la récupération
# The disclosure over the log's last lines.
shell-details = Détails
# Hide details.
shell-hide-details = Masquer les détails
# The buttons beside Retry when the daemon left a log: open it, and copy what the screen says with the log's end, to paste in a report.
shell-open-log = Ouvrir le journal
# Copy diagnostics.
shell-copy-diagnostics = Copier les diagnostics
# Diagnostics copied.
shell-diagnostics-copied = Copié.
# The no-daemon screen as text: what it says, the log's path and end.
shell-diagnostics = Journal : { $display }
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-reason = Il a indiqué : { $why }. Corrigez cela, puis réessayez.
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-forbidden-place-next = Quittez Ensemblr, donnez à { $dirs } un dossier à lui ou supprimez la variable, puis rouvrez Ensemblr.
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-places-next = Vérifiez que HOME est défini et que { $dirs } contient un chemin absolu, quittez Ensemblr et rouvrez-le.
# The centre when the daemon speaks another protocol version.
shell-incompatible = Le daemon en cours d'exécution vient d'une autre version d'Ensemblr.
# Incompatible next.
shell-incompatible-next = Arrêtez-le en exécutant ceci dans un terminal, puis réessayez. Ensemblr démarre le daemon qui lui correspond.
# The command that stops it. The app can't ask it to stop: it refuses this version's handshake.
# Same as English.
shell-stop-old-daemon = pkill -x ensemblr-daemon
# An archived Workspace's changes when it changed nothing.
shell-no-changes = Aucun changement
# The button that widens History back to every Project.
shell-every-project = Afficher tous les projets
# History with nothing archived.
shell-nothing-archived = Rien d'archivé pour l'instant
# Nothing archived line.
shell-nothing-archived-line = Un espace de travail archivé garde sa branche et son travail, et revient d'ici.
shell-lock = Verrouiller contre la suppression groupée
shell-unlock = Déverrouiller
shell-locked-no-tick = Verrouillé contre la suppression groupée. Déverrouillez-le pour le sélectionner.
# The box over History's rows, with none ticked.
shell-select-all = Tout sélectionner
# The same box once some are ticked.
shell-selected = { $count } sélectionnés
# The button that deletes the ticked Workspaces, after asking.
shell-delete-selected = Supprimer { $count }
# Its dialog's title, for more than one; one alone asks as its row's Delete does.
shell-delete-many-title = Supprimer { $count } espaces de travail ?
# Its body.
shell-delete-many-body = Leur travail archivé, leurs worktree et les branches qu'ils ont créées disparaissent définitivement.

# The right panel's tab for the agents; keep it short.
# Same as English.
shell-right-panel-tab-agents = Agents
# The right panel's tab for every file in the Workspace; keep it short.
shell-right-panel-tab-all-files = Tous les fichiers
# The right panel's tab for the changes; keep it short.
shell-right-panel-tab-changes = Changements
# The right panel's tab for the pull request's checks; keep it short.
shell-right-panel-tab-checks = Vérifications
# The dock's tab that runs the setup script; keep it short.
shell-dock-tab-setup = Installation
# The dock's tab that runs the run script; keep it short.
shell-dock-tab-run = Exécution
# The dock's tab for a terminal; keep it short.
# Same as English.
shell-dock-tab-terminal = Terminal

# Why the daemon is down, in the no-daemon screen: it is the generic next step.
shell-down-log-says = Son journal en donne la raison. Corrigez cela, puis réessayez.
# The no-daemon screen's headline when the daemon stopped as it started.
shell-down-stopped = Le daemon Ensemblr s'est arrêté dès son démarrage.
# What to do when Ensemblr couldn't run the daemon at all.
shell-down-not-run = Ensemblr n'a pas pu l'exécuter. Vérifiez qu'il est installé, puis réessayez.
# The no-daemon screen's headline when the daemon refused the folder it was given.
shell-down-forbidden-place = Le daemon refuse d'utiliser ce dossier. Il appartient à un autre canal d'Ensemblr, à Ensemblr 0.2 ou à Concierge.
# The no-daemon screen's headline when something else sits where the daemon's socket goes.
shell-down-socket-occupied = Un autre élément occupe l'emplacement prévu pour le socket du daemon.
# What to do when something else sits where the daemon's socket goes.
shell-down-socket-occupied-next = Déplacez-le ou supprimez-le, puis réessayez.
# The no-daemon screen's headline when the daemon couldn't listen on its socket.
shell-down-listen = Le daemon n'a pas pu écouter sur son socket.
# The no-daemon screen's headline when the daemon couldn't prepare one of its folders.
shell-down-directory = Le daemon n'a pas pu préparer l'un de ses dossiers.
# What to do when the daemon couldn't prepare one of its folders.
shell-down-directory-next = Son journal nomme le dossier et l'erreur. Corrigez cela, puis réessayez.
# The no-daemon screen's headline when the daemon couldn't start watching files.
shell-down-watch = Le daemon n'a pas pu commencer à surveiller les fichiers.
# The no-daemon screen's headline when the daemon couldn't read an environment variable.
shell-down-environment = Le daemon n'a pas pu lire l'une de ses variables d'environnement.
# What to do when the daemon couldn't read an environment variable.
shell-down-environment-next = Son journal nomme la variable. Corrigez-la ou supprimez-la, quittez Ensemblr et rouvrez-le.
# The no-daemon screen's headline when the daemon couldn't work out where to keep its files.
shell-down-places = Le daemon n'a pas pu déterminer où conserver ses fichiers.

# A Workspace with no changes against its Base branch, in the title band.
shell-changes-none = Aucun changement pour l'instant
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-files = { $files ->
        [one] { $files } fichier
       *[other] { $files } fichiers
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added = +{ $added } · { $files ->
        [one] { $files } fichier
       *[other] { $files } fichiers
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-removed = −{ $removed } · { $files ->
        [one] { $files } fichier
       *[other] { $files } fichiers
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added-removed = +{ $added } −{ $removed } · { $files ->
        [one] { $files } fichier
       *[other] { $files } fichiers
    }
# History's title line: how many Workspaces are archived.
shell-archived = { $count ->
        [one] { $count } espace de travail archivé
       *[other] { $count } espaces de travail archivés
    }
# History's title line narrowed to one Project.
shell-archived-in = { $count ->
        [one] { $count } espace de travail archivé dans { $project }
       *[other] { $count } espaces de travail archivés dans { $project }
    }
