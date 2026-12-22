## Create from…'s words, and the Project header menu's that open it and its neighbours.
# A tab's name. Case: pull-requests.
create_from-tab-pull-requests = { $forge ->
    [gitlab] Merge-Requests
   *[other] Pull Requests
}
# A tab's name. Case: branches.
# Same as English.
create_from-tab-branches = Branches
# A tab's name. Case: issues.
# Same as English.
create_from-tab-issues = Issues
# What the search field says it searches, on `tab`. Case: pull-requests.
create_from-search-pull-requests = Nach Titel, Nummer oder Autor suchen
# What the search field says it searches, on `tab`. Case: branches.
create_from-search-branches = Nach Namen suchen
# What the search field says it searches, on `tab`. Case: issues.
create_from-search-issues = Nach Vorgangs-ID oder Titel suchen
# The list while the daemon is asked.
create_from-loading = Lädt…
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests = { $forge ->
    [gitlab] Keine Merge-Requests gefunden.
   *[other] Keine Pull Requests gefunden.
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests-2 = { $forge ->
    [gitlab] Keine offenen Merge-Requests.
   *[other] Keine offenen Pull Requests.
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches = Keine Branches gefunden.
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches-2 = Keine Branches.
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues = Keine Vorgänge, die in diesem Repository auf Bearbeitung warten, passen zur Auswahl.
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues-2 = In diesem Repository warten keine Vorgänge auf Bearbeitung.
# The Pull requests tab of a Project with no GitHub or GitLab remote.
create_from-not-on-forge = Dieses Projekt hat kein GitHub- oder GitLab-Remote, daher gibt es hier keine Pull- oder Merge-Requests.
# The default choice in the Issues tab's Linear and Kaneo project filter.
create_from-all-projects = Alle Linear- und Kaneo-Projekte
create_from-issues-loading = Vorgänge von { $machine } werden geladen…
# The Issues list with nothing in it because the repository's Machine can't be reached. $machine is its name.
create_from-issues-offline = { $machine } ist nicht erreichbar, deshalb lassen sich die Vorgänge nicht laden. Sie werden geladen, sobald die Verbindung wieder steht.
# The Issues list with nothing in it because $machine's issues couldn't be read.
create_from-issues-failed = { $machine }: Die Vorgänge konnten nicht geladen werden.
# The button from an empty Issues list to the Issues view.
create_from-open-issues = Issues öffnen
# The destination Machine picker's tooltip; the picker shows the Machine's name.
create_from-machine-tip = Computer, der den Workspace anlegt
# The destination Project button's tooltip.
create_from-workspace-destination = Ziel für den Workspace
# The button that cuts a new branch.
create_from-create = Erstellen
# The button that takes a branch over, its pull request with it.
create_from-continue = Fortfahren
# See [`CONTINUE`].
create_from-continue-tip = Direkt auf diesem Branch arbeiten. Sein Pull- oder Merge-Request bleibt beim Workspace.
# The button that opens the Workspace that has the branch.
create_from-open = Öffnen
# The button that cuts a new branch from the row's tip.
create_from-new-branch = Neuer Branch
# See [`NEW_BRANCH`].
create_from-new-branch-tip = Einen neuen Branch vom neuesten Commit dieses Branches starten. Er wird in diesen Branch zurückgemergt.
# Why a fork's pull request has no button.
create_from-from-a-fork = Aus einem Fork
# The chosen row's button while its Workspace is made.
create_from-creating = Erstellt…
# The chosen row's button after its Workspace couldn't be made.
create_from-try-again = Erneut versuchen
# Why nothing was made: the Project makes one Workspace at a time.
create_from-one-at-a-time = In diesem Projekt wird gerade ein anderer Workspace erstellt. Versuchen Sie es gleich noch einmal.
# A draft pull request's pill.
create_from-author-draft = { $author } · Entwurf
# A branch only the remote has.
# Same as English.
create_from-remote = Remote
# The Project header menu's items, in Title Case as every menu is.
create_from-new-workspace = Neuer Workspace
# See [`NEW_WORKSPACE`].
create_from-create-from = Workspace erstellen aus…
# See [`NEW_WORKSPACE`].
create_from-workspace-archive = Workspace-Archiv
# See [`NEW_WORKSPACE`].
create_from-repository-settings = Repository-Einstellungen
# See [`NEW_WORKSPACE`].
create_from-delete-repository = Repository löschen…
# The delete dialog's title.
create_from-delete-title = { $project } löschen?
# What deleting a Project with no live Workspace does.
create_from-delete-body = { $archived ->
        [0] Ensemblr vergisst das Repository. Der Ordner { $path } und sein gesamter Inhalt bleiben auf dem Datenträger.
        [one] Ensemblr vergisst das Repository und seinen archivierten Workspace. Der Ordner { $path } und sein gesamter Inhalt bleiben auf dem Datenträger.
       *[other] Ensemblr vergisst das Repository und seine { $archived } archivierten Workspaces. Der Ordner { $path } und sein gesamter Inhalt bleiben auf dem Datenträger.
    }
# The delete dialog's title while live Workspaces block it: it says what holds instead of asking what it can't do.
create_from-delete-blocked-title = { $project } lässt sich noch nicht löschen
# Why a Project with live Workspaces can't be deleted yet.
create_from-delete-blocked = { $live ->
        [one] Archivieren Sie zuerst seinen Workspace. Ensemblr löscht ein Repository nur, wenn kein Workspace mehr darin ist.
       *[other] Archivieren Sie zuerst seine { $live } Workspaces. Ensemblr löscht ein Repository nur, wenn kein Workspace mehr darin ist.
    }
create_from-delete-locked = { $locked ->
        [one] { $locked } archivierter Workspace darin ist gesperrt. Entsperren oder löschen Sie ihn zuerst im Verlauf.
       *[other] { $locked } archivierte Workspaces darin sind gesperrt. Entsperren oder löschen Sie sie zuerst im Verlauf.
    }
# The delete dialog's red button.
create_from-delete = Repository löschen
# The delete dialog's button when nothing can be done yet.
create_from-close = Schließen
