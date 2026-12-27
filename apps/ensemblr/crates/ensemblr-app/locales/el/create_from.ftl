## Create from…'s words, and the Project header menu's that open it and its neighbours.

# A tab's name. Case: pull-requests.
# Same as English.
create_from-tab-pull-requests = { $forge ->
    [gitlab] Αιτήματα συγχώνευσης
   *[other] Pull requests
}
# A tab's name. Case: branches.
create_from-tab-branches = Κλάδοι
# A tab's name. Case: issues.
create_from-tab-issues = Ζητήματα
# What the search field says it searches, on `tab`. Case: pull-requests.
create_from-search-pull-requests = Αναζήτηση με τίτλο, αριθμό ή συντάκτη
# What the search field says it searches, on `tab`. Case: branches.
create_from-search-branches = Αναζήτηση με όνομα
# What the search field says it searches, on `tab`. Case: issues.
create_from-search-issues = Αναζήτηση με αναγνωριστικό ή τίτλο ζητήματος
# The list while the daemon is asked.
create_from-loading = Φόρτωση…
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests = { $forge ->
    [gitlab] Κανένα αίτημα συγχώνευσης δεν ταιριάζει με την αναζήτησή σας.
   *[other] Κανένα pull request δεν ταιριάζει με την αναζήτησή σας.
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests-2 = { $forge ->
    [gitlab] Δεν υπάρχουν ανοιχτά αιτήματα συγχώνευσης.
   *[other] Δεν υπάρχουν ανοιχτά pull requests.
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches = Κανένας κλάδος δεν ταιριάζει με την αναζήτησή σας.
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches-2 = Δεν υπάρχουν κλάδοι.
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues = Δεν ταιριάζουν ζητήματα που εκκρεμούν σε αυτό το αποθετήριο.
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues-2 = Δεν υπάρχουν ζητήματα που εκκρεμούν σε αυτό το αποθετήριο.
# The Pull requests tab of a Project with no GitHub or GitLab remote.
create_from-not-on-forge = Αυτό το έργο δεν έχει απομακρυσμένο αποθετήριο στο GitHub ή στο GitLab, επομένως δεν έχει εδώ pull requests ή αιτήματα συγχώνευσης.
# The default choice in the Issues tab's Linear and Kaneo project filter.
create_from-all-projects = Όλα τα έργα Linear και Kaneo
create_from-issues-loading = Φόρτωση ζητημάτων από «{ $machine }»…
# The Issues list with nothing in it because the repository's Machine can't be reached. $machine is its name.
create_from-issues-offline = Δεν είναι δυνατή η σύνδεση με «{ $machine }», οπότε τα ζητήματά του δεν μπορούν να φορτωθούν. Θα φορτωθούν όταν συνδεθεί ξανά.
# The Issues list with nothing in it because $machine's issues couldn't be read.
create_from-issues-failed = Δεν ήταν δυνατή η φόρτωση ζητημάτων από «{ $machine }».
# The button from an empty Issues list to the Issues view.
create_from-open-issues = Άνοιγμα Ζητημάτων
# The destination Machine picker's tooltip; the picker shows the Machine's name.
# The destination Project button's tooltip.
create_from-repository-tip = Αποθετήριο
# The button that cuts a new branch.
create_from-create = Δημιουργία
# The button that takes a branch over, its pull request with it.
create_from-continue = Συνέχεια
# See [`CONTINUE`].
create_from-continue-tip = Δουλέψτε στον ίδιο τον κλάδο. Το pull request ή το αίτημα συγχώνευσής του μένει με τον χώρο εργασίας.
# The button that opens the Workspace that has the branch.
create_from-open = Άνοιγμα
# The button that cuts a new branch from the row's tip.
create_from-new-branch = Νέος κλάδος
# See [`NEW_BRANCH`].
create_from-new-branch-tip = Ξεκινήστε νέο κλάδο από το τελευταίο commit αυτού. Επιστρέφει με merge σε αυτόν τον κλάδο.
# A pull or merge request's tag when its head repository can't be named, after its author.
create_from-from-a-fork = Από fork
# A pull or merge request's tag: its author and the repository it comes from. $author is a login, $repository an owner/name or From a fork.
create_from-author-from = { $author } · { $repository }
# The row's Create button for a pull or merge request from another repository.
create_from-fork-tip = Ξεκινά δικό σας κλάδο από τα commits αυτού του αιτήματος. Αποκτά δικό του pull request ή αίτημα συγχώνευσης.
# The question before running another repository's code. $repository is its owner/name.
create_from-fork-ask-title = Να εκτελεστεί κώδικας από το { $repository };
# The same question when the repository can't be named.
create_from-fork-ask-title-gone = Να εκτελεστεί κώδικας από διαγραμμένο ή ιδιωτικό fork;
# The question's words. $request is the pull or merge request, like #12 or !12. $author is its author's login. $commit is the short commit id.
create_from-fork-ask-body = Το { $request } από τον χρήστη { $author } προέρχεται από αποθετήριο που δεν είναι δικό σας. Στον νέο χώρο εργασίας, το script ρύθμισης, οι agents και τα τερματικά εκτελούν αυτόν τον κώδικα με πρόσβαση στα αρχεία σας, στις συνδέσεις σας και στα μυστικά αυτού του αποθετηρίου. Το Ensemblr δεν τον απομονώνει σε sandbox. Διαβάστε πρώτα τις αλλαγές στη σελίδα του αιτήματος. Αυτό ισχύει μόνο για το commit { $commit }.
# The question's button.
create_from-fork-ask-ok = Εκτέλεση
# The chosen row's button while its Workspace is made.
create_from-creating = Δημιουργία…
# The chosen row's button after its Workspace couldn't be made.
create_from-try-again = Νέα προσπάθεια
# Why nothing was made: the Project makes one Workspace at a time.
create_from-one-at-a-time = Δημιουργείται ήδη άλλος χώρος εργασίας σε αυτό το έργο. Δοκιμάστε ξανά σε λίγο.
# A draft pull request's tag: its author and that it is a draft. $author is the author's login.
create_from-author-draft = { $author } · Πρόχειρο
# A branch only the remote has.
create_from-remote = Απομακρυσμένο
# The Project header menu's items, in Title Case as every menu is.
create_from-new-workspace = Νέος χώρος εργασίας
# See [`NEW_WORKSPACE`].
create_from-create-from = Δημιουργία χώρου εργασίας από…
# See [`NEW_WORKSPACE`].
create_from-workspace-archive = Αρχείο χώρων εργασίας
# See [`NEW_WORKSPACE`].
create_from-repository-settings = Ρυθμίσεις αποθετηρίου
# See [`NEW_WORKSPACE`].
create_from-delete-repository = Διαγραφή αποθετηρίου…
# The delete dialog's title.
create_from-delete-title = Διαγραφή του { $project };
# What deleting a Project with no live Workspace does.
create_from-delete-body = { $archived ->
        [0] Το Ensemblr ξεχνά το αποθετήριο. Ο φάκελος { $path } και όλα όσα περιέχει μένουν στον δίσκο.
        [one] Το Ensemblr ξεχνά το αποθετήριο και τον αρχειοθετημένο χώρο εργασίας του. Ο φάκελος { $path } και όλα όσα περιέχει μένουν στον δίσκο.
       *[other] Το Ensemblr ξεχνά το αποθετήριο και τους { $archived } αρχειοθετημένους χώρους εργασίας του. Ο φάκελος { $path } και όλα όσα περιέχει μένουν στον δίσκο.
    }
# The delete dialog's title while live Workspaces block it: it says what holds instead of asking what it can't do.
create_from-delete-blocked-title = Δεν είναι ακόμη δυνατή η διαγραφή του { $project }
# Why a Project with live Workspaces can't be deleted yet.
create_from-delete-blocked = { $live ->
        [one] Αρχειοθετήστε πρώτα τον χώρο εργασίας του. Το Ensemblr διαγράφει ένα αποθετήριο μόνο όταν δεν έχει μείνει κανένας χώρος εργασίας σε αυτό.
       *[other] Αρχειοθετήστε πρώτα τους { $live } χώρους εργασίας του. Το Ensemblr διαγράφει ένα αποθετήριο μόνο όταν δεν έχει μείνει κανένας χώρος εργασίας σε αυτό.
    }
create_from-delete-locked = { $locked ->
        [one] { $locked } αρχειοθετημένος χώρος εργασίας του είναι κλειδωμένος. Ξεκλειδώστε τον ή διαγράψτε τον πρώτα από το Ιστορικό.
       *[other] { $locked } αρχειοθετημένοι χώροι εργασίας του είναι κλειδωμένοι. Ξεκλειδώστε τους ή διαγράψτε τους πρώτα από το Ιστορικό.
    }
create_from-delete-body-machines = { $archived ->
        [0] Το Ensemblr ξεχνά το αποθετήριο παντού όπου έχει κλωνοποιηθεί ({ $machines }). Οι φάκελοι μένουν στον δίσκο.
        [one] Το Ensemblr ξεχνά το αποθετήριο παντού όπου έχει κλωνοποιηθεί ({ $machines }) και διαγράφει τον αρχειοθετημένο χώρο εργασίας του. Οι φάκελοι μένουν στον δίσκο.
       *[other] Το Ensemblr ξεχνά το αποθετήριο παντού όπου έχει κλωνοποιηθεί ({ $machines }) και διαγράφει τους { $archived } αρχειοθετημένους χώρους εργασίας του. Οι φάκελοι μένουν στον δίσκο.
    }
create_from-delete-unreachable = { $count ->
        [one] Δεν είναι δυνατή η σύνδεση με: { $machines }. Τυχόν αντίγραφο εκεί μένει και εμφανίζεται ξανά στη λίστα όταν επιστρέψει.
       *[other] Δεν είναι δυνατή η σύνδεση με: { $machines }. Τυχόν αντίγραφα εκεί μένουν και εμφανίζονται ξανά στη λίστα όταν επιστρέψουν.
    }
create_from-delete-kept = Το αποθετήριο έμεινε στον υπολογιστή { $machine }. { $reason }
create_from-delete-blocked-machines = { $live ->
        [one] Αρχειοθετήστε πρώτα τον χώρο εργασίας του σε: { $machines }. Το Ensemblr διαγράφει ένα αποθετήριο μόνο όταν δεν έχει μείνει κανένας χώρος εργασίας σε αυτό.
       *[other] Αρχειοθετήστε πρώτα τους { $live } χώρους εργασίας του σε: { $machines }. Το Ensemblr διαγράφει ένα αποθετήριο μόνο όταν δεν έχει μείνει κανένας χώρος εργασίας σε αυτό.
    }
create_from-delete-locked-machines = { $locked ->
        [one] { $locked } αρχειοθετημένος χώρος εργασίας του σε { $machines } είναι κλειδωμένος. Ξεκλειδώστε τον ή διαγράψτε τον πρώτα από το Ιστορικό.
       *[other] { $locked } αρχειοθετημένοι χώροι εργασίας του σε { $machines } είναι κλειδωμένοι. Ξεκλειδώστε τους ή διαγράψτε τους πρώτα από το Ιστορικό.
    }
# The delete dialog's red button.
create_from-delete = Διαγραφή αποθετηρίου
