## The sidebar's words: the nav, the rows' accessible names, the footer's health phrases, and the dialogs its rows open (phase 7, Builder B).

# The raised button at the top, and its menu's other two ways to add a Project (Open project… is [`OPEN_PROJECT`]).
sidebar-new-project = Nouveau projet
# Open repository: clones from GitHub, GitLab or any git address.
sidebar-open-hosted-project = Ouvrir un dépôt…
# Quick start.
sidebar-quick-start = Démarrage rapide…
# The search button's tooltip.
sidebar-search = Rechercher des projets et des espaces de travail
# The filter field's placeholder.
sidebar-filter-placeholder = Filtrer projets et espaces
# The nav's rows.
sidebar-board = Tableau
# History.
sidebar-history = Historique
# The Issues view, while a tracker account is connected.
# Same as English.
sidebar-issues = Tickets
# Needs you.
sidebar-needs-you = À traiter
# The pinned group's header.
sidebar-pinned = Épinglés
# The Projects' header, below the pinned group.
sidebar-projects = Projets
# A Project header's + button's tooltip, naming the Project it adds to.
sidebar-new-in = Nouvel espace de travail dans { $project }
# A row's menu button.
sidebar-row-menu = Plus
# The empty sidebar.
sidebar-no-projects = Aucun projet pour l'instant.
# Its action.
sidebar-open-project = Ouvrir un projet
# New project's menu item that opens a folder.
sidebar-open-project-item = Ouvrir un projet…
# The folder picker's button.
sidebar-open-project-prompt = Ouvrir
# A filter that matches nothing.
sidebar-no-matches = Aucun projet ni espace de travail ne correspond.
# The footer's help button.
sidebar-shortcuts = Raccourcis clavier
# The rename dialog.
sidebar-rename-title = Renommer l'espace de travail
# Its button.
sidebar-rename = Renommer
# Its note: what follows the name.
sidebar-rename-note = Une branche créée par cet espace de travail suit le nouveau nom.
# The archive dialog's title.
sidebar-archive-title = Archiver { $name } ?
# Its body.
sidebar-archive-body = Son worktree est supprimé ; l'historique conserve son travail pour le restaurer. Les fichiers ignorés par git sont supprimés, sauf .context et ceux que couvre « Fichiers à copier ».
# Its button.
sidebar-archive = Archiver
# The delete dialog's title.
sidebar-delete-title = Supprimer { $name } ?
# Its body.
sidebar-delete-body = Son travail archivé, son worktree et la branche qu'il a créée disparaissent définitivement.
# Its button.
sidebar-delete = Supprimer
# A Harness's name. Case: claude-code.
# Same as English.
sidebar-harness-claude-code = Claude Code
# A Harness's name. Case: codex.
# Same as English.
sidebar-harness-codex = Codex
# A Harness's name. Case: pi.
# Same as English.
sidebar-harness-pi = Pi
# Muse Code's name.
# Same as English.
sidebar-harness-muse = Muse Code
# A Harness's name. Case: fake.
sidebar-harness-fake = L'agent de test
# What a mark says to a screen reader and in its tooltip. Case: idle.
sidebar-mark-name-idle = Inactif
# What a mark says to a screen reader and in its tooltip. Case: working.
sidebar-mark-name-working = En cours de travail
# What a mark says to a screen reader and in its tooltip. Case: needs-approval.
sidebar-mark-name-needs-approval = À traiter : une approbation
# What a mark says to a screen reader and in its tooltip. Case: needs-answer.
sidebar-mark-name-needs-answer = À traiter : une question
# What a mark says to a screen reader and in its tooltip. Case: needs-password.
sidebar-mark-name-needs-password = À traiter : un mot de passe
# What a mark says to a screen reader and in its tooltip. Case: needs-review.
sidebar-mark-name-needs-review = À traiter : un plan à relire
# What a mark says to a screen reader and in its tooltip. Case: needs-notification.
sidebar-mark-name-needs-notification = À traiter : un agent a laissé un message
# What a mark says to a screen reader and in its tooltip. Case: finished.
sidebar-mark-name-finished = Terminé, non lu
# A Workspace mark's tooltip for a failed Session: its `session`'s name ahead of what `said` says.
sidebar-session-failed = { $session } : { $said }
# Where a Workspace's branch and pull request stand, in words.
# Same as English.
sidebar-git-name-number = { $forge ->
    [gitlab] Demande de fusion !{ $number }
   *[other] Pull request #{ $number }
}
# What a Workspace's pull request is called before its number is known.
# Same as English.
sidebar-git-name-pull-request = { $forge ->
    [gitlab] Demande de fusion
   *[other] Pull request
}
# Where a Workspace's branch and pull request stand, in words. Case: branch.
sidebar-git-name-branch = { $forge ->
    [gitlab] Pas encore de demande de fusion
   *[other] Pas encore de pull request
}
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-draft = { $pr } · brouillon
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-open = { $pr } ouverte
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-checking = { $pr } ouverte · vérifications en cours
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-failing = { $pr } ouverte · vérifications en échec
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-conflicting = { $pr } ouverte · en conflit avec sa base
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-ready = { $pr } ouverte · prête à fusionner
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-merged = { $pr } fusionnée
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-closed = { $pr } fermée
# Where a Workspace's branch and pull request stand, in words. Case: done.
sidebar-git-name-done = Archivé
# The footer's phrase and each popover line's. Case: ready.
sidebar-health-ready = Prêt
# The footer's phrase and each popover line's. Case: checking.
sidebar-health-checking = Vérification des agents
# The footer's phrase and each popover line's. Case: connecting.
sidebar-health-connecting = Connexion
# The footer's phrase and each popover line's. Case: unreachable.
sidebar-health-unreachable = Daemon arrêté
# The footer's phrase and each popover line's. Case: incompatible.
sidebar-health-incompatible = Le daemon doit redémarrer
# The footer's phrase and each popover line's. Case: no-agent.
sidebar-health-no-agent = Aucun agent installé
# The footer's phrase and each popover line's.
sidebar-health-setup = { $setup } à corriger
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-installed = { $harness } non installé
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-executable = { $harness } ne peut pas démarrer
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-version-unreadable = { $harness } n'a pas donné sa version
# The footer's phrase: the Harness is older than Ensemblr can run. harness: its name.
sidebar-health-harness-too-old = { $harness } est trop ancien
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-signed-in = { $harness } non connecté
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-no-models = { $harness } ne propose aucun modèle
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-timed-out = { $harness } n'a pas répondu
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-models-unreadable = Modèles de { $harness } illisibles
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-installed = Non installé
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-executable = Ne peut pas démarrer
# A popover line's state for a Harness with a problem.
sidebar-line-state-version-unreadable = Version non donnée
# A Harness's state beside its name: older than Ensemblr can run.
sidebar-line-state-too-old = Trop ancien
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-signed-in = Non connecté
# A popover line's state for a Harness with a problem.
sidebar-line-state-no-models = Aucun modèle
# A popover line's state for a Harness with a problem.
sidebar-line-state-timed-out = Pas de réponse
# A popover line's state for a Harness with a problem.
sidebar-line-state-models-unreadable = Modèles illisibles
# What a popover line is about. Case: daemon.
# Same as English.
sidebar-line-daemon = Daemon
# A popover line's state, after its subject. Case: ready.
sidebar-line-state-ready = Prêt
# A popover line's state, after its subject. Case: checking.
sidebar-line-state-checking = Vérification
# A popover line's state, after its subject. Case: connecting.
sidebar-line-state-connecting = Connexion
# A popover line's state, after its subject. Case: unreachable.
sidebar-line-state-unreachable = Arrêté
# A popover line's state, after its subject. Case: incompatible.
sidebar-line-state-incompatible = Autre version
# A popover line's state, after its subject. Case: no-agent.
sidebar-line-state-no-agent = Aucun installé
# A popover line's state, after its subject. Case: setup.
sidebar-line-state-setup = À corriger
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script-port = { $script } tourne sur :{ $port }
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script = { $script } tourne
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-shell = { $command } tourne dans { $shell }
