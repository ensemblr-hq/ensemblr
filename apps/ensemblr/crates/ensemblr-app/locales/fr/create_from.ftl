## Create from…'s words, and the Project header menu's that open it and its neighbours.

# A tab's name. Case: pull-requests.
create_from-tab-pull-requests = { $forge ->
    [gitlab] Demandes de fusion
   *[other] Pull request
}
# A tab's name. Case: branches.
# Same as English.
create_from-tab-branches = Branches
# A tab's name. Case: issues.
create_from-tab-issues = Tickets
# What the search field says it searches, on `tab`. Case: pull-requests.
create_from-search-pull-requests = Rechercher par titre, numéro ou auteur
# What the search field says it searches, on `tab`. Case: branches.
create_from-search-branches = Rechercher par nom
# What the search field says it searches, on `tab`. Case: issues.
create_from-search-issues = Rechercher par identifiant ou titre du ticket
# The list while the daemon is asked.
create_from-loading = Chargement…
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests = { $forge ->
    [gitlab] Aucune demande de fusion ne correspond à votre recherche.
   *[other] Aucune pull request ne correspond à votre recherche.
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests-2 = { $forge ->
    [gitlab] Aucune demande de fusion ouverte.
   *[other] Aucune pull request ouverte.
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches = Aucune branche ne correspond à votre recherche.
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches-2 = Aucune branche.
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues = Aucun ticket en attente dans ce dépôt ne correspond.
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues-2 = Aucun ticket n’est en attente dans ce dépôt.
# The Pull requests tab of a Project with no GitHub or GitLab remote.
create_from-not-on-forge = Ce projet n'a pas de dépôt distant GitHub ou GitLab, donc aucune pull request ni demande de fusion ici.
# The default choice in the Issues tab's Linear and Kaneo project filter.
create_from-all-projects = Tous les projets Linear et Kaneo
create_from-issues-loading = Chargement des tickets de { $machine }…
# The Issues list with nothing in it because the repository's Machine can't be reached. $machine is its name.
create_from-issues-offline = Impossible de joindre { $machine } : ses tickets ne peuvent pas être chargés. Ils se chargeront à la reconnexion.
# The Issues list with nothing in it because $machine's issues couldn't be read.
create_from-issues-failed = Impossible de charger les tickets de { $machine }.
# The button from an empty Issues list to the Issues view.
create_from-open-issues = Ouvrir les tickets
# The destination Machine picker's tooltip; the picker shows the Machine's name.
# The destination Project button's tooltip.
create_from-repository-tip = Dépôt
# The button that cuts a new branch.
create_from-create = Créer
# The button that takes a branch over, its pull request with it.
create_from-continue = Continuer
# See [`CONTINUE`].
create_from-continue-tip = Travailler sur cette branche elle-même. Sa pull request ou demande de fusion reste avec l'espace de travail.
# The button that opens the Workspace that has the branch.
create_from-open = Ouvrir
# The button that cuts a new branch from the row's tip.
create_from-new-branch = Nouvelle branche
# See [`NEW_BRANCH`].
create_from-new-branch-tip = Démarrer une nouvelle branche depuis le dernier commit de celle-ci. Elle fusionne en retour dans cette branche.
# A pull or merge request's tag when its head repository can't be named, after its author.
create_from-from-a-fork = Depuis un fork
# A pull or merge request's tag: its author and the repository it comes from. $author is a login, $repository an owner/name or From a fork.
create_from-author-from = { $author } · { $repository }
# The row's Create button for a pull or merge request from another repository.
create_from-fork-tip = Crée votre propre branche à partir des commits de cette demande. Elle aura sa propre pull request ou demande de fusion.
# The question before running another repository's code. $repository is its owner/name.
create_from-fork-ask-title = Exécuter du code de { $repository } ?
# The same question when the repository can't be named.
create_from-fork-ask-title-gone = Exécuter du code d'un fork supprimé ou privé ?
# The question's words. $request is the pull or merge request, like #12 or !12. $author is its author's login. $commit is the short commit id.
create_from-fork-ask-body = { $request } de { $author } vient d'un dépôt qui n'est pas le vôtre. Dans le nouvel espace de travail, son script de configuration, les agents et les terminaux exécutent ce code avec accès à vos fichiers, vos connexions et les secrets de ce dépôt. Ensemblr ne l'isole pas dans un bac à sable. Lisez d'abord les changements sur la page de la demande. Cela ne vaut que pour le commit { $commit }.
# The question's button.
create_from-fork-ask-ok = Exécuter
# The chosen row's button while its Workspace is made.
create_from-creating = Création…
# The chosen row's button after its Workspace couldn't be made.
create_from-try-again = Réessayer
# Why nothing was made: the Project makes one Workspace at a time.
create_from-one-at-a-time = Un autre espace de travail est en cours de création dans ce projet. Réessayez dans un instant.
# A draft pull request's tag: its author and that it is a draft. $author is the author's login.
create_from-author-draft = { $author } · Brouillon
# A branch only the remote has.
create_from-remote = Distante
# The Project header menu's items, in Title Case as every menu is.
create_from-new-workspace = Nouvel espace de travail
# See [`NEW_WORKSPACE`].
create_from-create-from = Créer un espace de travail depuis…
# See [`NEW_WORKSPACE`].
create_from-workspace-archive = Archive des espaces de travail
# See [`NEW_WORKSPACE`].
create_from-repository-settings = Réglages du dépôt
# See [`NEW_WORKSPACE`].
create_from-delete-repository = Supprimer le dépôt…
# The delete dialog's title.
create_from-delete-title = Supprimer { $project } ?
# What deleting a Project with no live Workspace does.
create_from-delete-body = { $archived ->
        [0] Ensemblr oublie le dépôt. Le dossier { $path } et tout son contenu restent sur le disque.
        [one] Ensemblr oublie le dépôt et son espace de travail archivé. Le dossier { $path } et tout son contenu restent sur le disque.
       *[other] Ensemblr oublie le dépôt et ses { $archived } espaces de travail archivés. Le dossier { $path } et tout son contenu restent sur le disque.
    }
# The delete dialog's title while live Workspaces block it: it says what holds instead of asking what it can't do.
create_from-delete-blocked-title = Impossible de supprimer { $project } pour l'instant
# Why a Project with live Workspaces can't be deleted yet.
create_from-delete-blocked = { $live ->
        [one] Archivez d'abord son espace de travail. Ensemblr ne supprime un dépôt que lorsqu'il n'y reste plus aucun espace de travail.
       *[other] Archivez d'abord ses { $live } espaces de travail. Ensemblr ne supprime un dépôt que lorsqu'il n'y reste plus aucun espace de travail.
    }
create_from-delete-locked = { $locked ->
        [one] { $locked } espace de travail archivé y est verrouillé. Déverrouillez-le ou supprimez-le d'abord dans l'historique.
       *[other] { $locked } espaces de travail archivés y sont verrouillés. Déverrouillez-les ou supprimez-les d'abord dans l'historique.
    }
create_from-delete-body-machines = { $archived ->
        [0] Ensemblr oublie le dépôt partout où il est cloné ({ $machines }). Les dossiers restent sur le disque.
        [one] Ensemblr oublie le dépôt partout où il est cloné ({ $machines }) et supprime son espace de travail archivé. Les dossiers restent sur le disque.
       *[other] Ensemblr oublie le dépôt partout où il est cloné ({ $machines }) et supprime ses { $archived } espaces de travail archivés. Les dossiers restent sur le disque.
    }
create_from-delete-unreachable = { $count ->
        [one] { $machines } est injoignable : une copie qui s'y trouve reste et réapparaît dans la liste à son retour.
       *[other] Injoignables : { $machines }. Les copies qui s'y trouvent restent et réapparaissent dans la liste à leur retour.
    }
create_from-delete-kept = { $machine } a conservé le dépôt. { $reason }
create_from-delete-blocked-machines = { $live ->
        [one] Archivez d'abord son espace de travail sur { $machines }. Ensemblr ne supprime un dépôt que lorsqu'il n'y reste plus aucun espace de travail.
       *[other] Archivez d'abord ses { $live } espaces de travail sur { $machines }. Ensemblr ne supprime un dépôt que lorsqu'il n'y reste plus aucun espace de travail.
    }
create_from-delete-locked-machines = { $locked ->
        [one] { $locked } espace de travail archivé y est verrouillé sur { $machines }. Déverrouillez-le ou supprimez-le d'abord dans l'historique.
       *[other] { $locked } espaces de travail archivés y sont verrouillés sur { $machines }. Déverrouillez-les ou supprimez-les d'abord dans l'historique.
    }
# The delete dialog's red button.
create_from-delete = Supprimer le dépôt
