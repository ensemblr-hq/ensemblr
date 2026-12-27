## Create from…'s words, and the Project header menu's that open it and its neighbours.

# A tab's name. Case: pull-requests.
create_from-tab-pull-requests = { $forge ->
    [gitlab] Richieste di merge
   *[other] Pull request
}
# A tab's name. Case: branches.
create_from-tab-branches = Branch
# A tab's name. Case: issues.
create_from-tab-issues = Issue
# What the search field says it searches, on `tab`. Case: pull-requests.
create_from-search-pull-requests = Cerca per titolo, numero o autore
# What the search field says it searches, on `tab`. Case: branches.
create_from-search-branches = Cerca per nome
# What the search field says it searches, on `tab`. Case: issues.
create_from-search-issues = Cerca per ID o titolo del ticket
# The list while the daemon is asked.
create_from-loading = Caricamento…
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests = { $forge ->
    [gitlab] Nessuna richiesta di merge corrisponde alla ricerca.
   *[other] Nessuna pull request corrisponde alla ricerca.
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests-2 = { $forge ->
    [gitlab] Nessuna richiesta di merge aperta.
   *[other] Nessuna pull request aperta.
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches = Nessun branch corrisponde alla ricerca.
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches-2 = Nessun branch.
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues = Nessun ticket da avviare in questo repository corrisponde.
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues-2 = Non ci sono ticket da avviare in questo repository.
# The Pull requests tab of a Project with no GitHub or GitLab remote.
create_from-not-on-forge = Il progetto non ha un remoto GitHub o GitLab, quindi qui non ci sono pull request né richieste di merge.
# The default choice in the Issues tab's Linear and Kaneo project filter.
create_from-all-projects = Tutti i progetti Linear e Kaneo
create_from-issues-loading = Caricamento dei ticket di { $machine }…
# The Issues list with nothing in it because the repository's Machine can't be reached. $machine is its name.
create_from-issues-offline = Impossibile raggiungere { $machine }, quindi i suoi ticket non si possono caricare. Si caricheranno quando si riconnetterà.
# The Issues list with nothing in it because $machine's issues couldn't be read.
create_from-issues-failed = Impossibile caricare i ticket di { $machine }.
# The button from an empty Issues list to the Issues view.
create_from-open-issues = Apri Issue
# The destination Machine picker's tooltip; the picker shows the Machine's name.
# The destination Project button's tooltip.
# Same as English.
create_from-repository-tip = Repository
# The button that cuts a new branch.
create_from-create = Crea
# The button that takes a branch over, its pull request with it.
create_from-continue = Continua
# See [`CONTINUE`].
create_from-continue-tip = Lavora su questo branch stesso. La sua pull request o richiesta di merge resta collegata allo spazio di lavoro.
# The button that opens the Workspace that has the branch.
create_from-open = Apri
# The button that cuts a new branch from the row's tip.
create_from-new-branch = Nuovo branch
# See [`NEW_BRANCH`].
create_from-new-branch-tip = Crea un nuovo branch dall’ultimo commit di questo branch. Verrà unito al branch di origine.
# A pull or merge request's tag when its head repository can't be named, after its author.
create_from-from-a-fork = Da un fork
# A pull or merge request's tag: its author and the repository it comes from. $author is a login, $repository an owner/name or From a fork.
create_from-author-from = { $author } · { $repository }
# The row's Create button for a pull or merge request from another repository.
create_from-fork-tip = Crea un tuo branch dai commit di questa richiesta. Avrà una propria pull request o richiesta di merge.
# The question before running another repository's code. $repository is its owner/name.
create_from-fork-ask-title = Eseguire codice da { $repository }?
# The same question when the repository can't be named.
create_from-fork-ask-title-gone = Eseguire codice da un fork eliminato o privato?
# The question's words. $request is the pull or merge request, like #12 or !12. $author is its author's login. $commit is the short commit id.
create_from-fork-ask-body = { $request } di { $author } proviene da un repository che non è tuo. Nel nuovo spazio di lavoro, lo script di configurazione, gli agenti e i terminali eseguono quel codice con accesso ai tuoi file, ai tuoi accessi e ai secret di questo repository. Ensemblr non lo isola in una sandbox. Leggi prima le modifiche nella pagina della richiesta. Vale solo per il commit { $commit }.
# The question's button.
create_from-fork-ask-ok = Esegui
# The chosen row's button while its Workspace is made.
create_from-creating = Creazione in corso…
# The chosen row's button after its Workspace couldn't be made.
create_from-try-again = Riprova
# Why nothing was made: the Project makes one Workspace at a time.
create_from-one-at-a-time = Il progetto sta già creando un altro spazio di lavoro. Riprova tra poco.
# A draft pull request's tag: its author and that it is a draft. $author is the author's login.
create_from-author-draft = { $author } · Bozza
# A branch only the remote has.
create_from-remote = Remoto
# The Project header menu's items, in Title Case as every menu is.
create_from-new-workspace = Nuovo spazio di lavoro
# See [`NEW_WORKSPACE`].
create_from-create-from = Crea spazio di lavoro da…
# See [`NEW_WORKSPACE`].
create_from-workspace-archive = Archivio degli spazi di lavoro
# See [`NEW_WORKSPACE`].
create_from-repository-settings = Impostazioni del repository
# See [`NEW_WORKSPACE`].
create_from-delete-repository = Elimina repository…
# The delete dialog's title.
create_from-delete-title = Eliminare { $project }?
# What deleting a Project with no live Workspace does.
create_from-delete-body = { $archived ->
        [0] Ensemblr rimuove il repository dall’app. La cartella { $path } e il suo contenuto restano sul disco.
        [one] Ensemblr rimuove il repository e lo spazio di lavoro archiviato dall’app. La cartella { $path } e il suo contenuto restano sul disco.
       *[other] Ensemblr rimuove il repository e i suoi { $archived } spazi di lavoro archiviati dall’app. La cartella { $path } e il suo contenuto restano sul disco.
    }
# The delete dialog's title while live Workspaces block it: it says what holds instead of asking what it can't do.
create_from-delete-blocked-title = Impossibile eliminare { $project } per ora
# Why a Project with live Workspaces can't be deleted yet.
create_from-delete-blocked = { $live ->
        [one] Archivia prima il suo spazio di lavoro. Ensemblr elimina il repository solo quando tutti i suoi spazi di lavoro sono archiviati.
       *[other] Archivia prima i suoi { $live } spazi di lavoro. Ensemblr elimina il repository solo quando tutti i suoi spazi di lavoro sono archiviati.
    }
create_from-delete-locked = { $locked ->
        [one] Contiene { $locked } spazio di lavoro archiviato e bloccato. Prima sbloccalo o eliminalo nella Cronologia.
       *[other] Contiene { $locked } spazi di lavoro archiviati e bloccati. Prima sbloccali o eliminali nella Cronologia.
    }
create_from-delete-body-machines = { $archived ->
        [0] Ensemblr rimuove il repository dall’app ovunque sia clonato ({ $machines }). Le cartelle restano sul disco.
        [one] Ensemblr rimuove il repository dall’app ovunque sia clonato ({ $machines }) ed elimina il suo spazio di lavoro archiviato. Le cartelle restano sul disco.
       *[other] Ensemblr rimuove il repository dall’app ovunque sia clonato ({ $machines }) ed elimina i suoi { $archived } spazi di lavoro archiviati. Le cartelle restano sul disco.
    }
create_from-delete-unreachable = { $count ->
        [one] { $machines } non è raggiungibile: un'eventuale copia lì resta e ricompare nell'elenco quando tornerà.
       *[other] Non raggiungibili: { $machines }. Eventuali copie lì restano e ricompaiono nell'elenco quando torneranno.
    }
create_from-delete-kept = { $machine } ha conservato il repository. { $reason }
create_from-delete-blocked-machines = { $live ->
        [one] Archivia prima il suo spazio di lavoro su { $machines }. Ensemblr elimina il repository solo quando tutti i suoi spazi di lavoro sono archiviati.
       *[other] Archivia prima i suoi { $live } spazi di lavoro su { $machines }. Ensemblr elimina il repository solo quando tutti i suoi spazi di lavoro sono archiviati.
    }
create_from-delete-locked-machines = { $locked ->
        [one] Contiene { $locked } spazio di lavoro archiviato e bloccato su { $machines }. Prima sbloccalo o eliminalo nella Cronologia.
       *[other] Contiene { $locked } spazi di lavoro archiviati e bloccati su { $machines }. Prima sbloccali o eliminali nella Cronologia.
    }
# The delete dialog's red button.
create_from-delete = Elimina repository
