## Phase 15's command labels, Settings pane names, theme names, and what a
## settings refusal or notice says.

# Menu and palette label: opens the Settings window.
settings-command-open-settings = Ρυθμίσεις…
# Menu and palette label: closes the Settings window.
settings-command-close-settings = Κλείσιμο ρυθμίσεων
# Menu and palette label: opens Repository Settings.
settings-command-open-repo-settings = Ρυθμίσεις αποθετηρίου…
# Menu and palette label: opens the command palette.
settings-command-show-palette = Παλέτα εντολών…
# Menu and palette label: runs the setup wizard.
settings-command-run-setup-wizard = Οδηγός εγκατάστασης…
# Menu and palette label: checks the setup again.
settings-command-recheck-setup = Νέος έλεγχος εγκατάστασης
# Menu and palette label: copies the diagnostics bundle to the clipboard.
settings-command-copy-diagnostics = Αντιγραφή πακέτου διαγνωστικών
# Menu and palette label: opens the file config.json; keep config.json as it is.
settings-command-open-config-file = Άνοιγμα του config.json
# Menu and palette label: opens the Workspace in the user's primary editor.
settings-command-open-in-primary = Άνοιγμα στον επεξεργαστή
# Menu and palette label: opens the Open in menu.
settings-command-open-in-menu = Άνοιγμα σε…
# Palette label for opening in a specific app.
settings-command-open-in-target = Άνοιγμα σε
# Menu and palette label: copies the Workspace's path.
settings-command-copy-path = Αντιγραφή διαδρομής
# Menu and palette label: opens a repository from GitHub, GitLab or any git address as a Project.
settings-command-open-hosted-project = Άνοιγμα αποθετηρίου…
# Menu and palette label: starts a Quick Start Project.
settings-command-quick-start = Γρήγορη εκκίνηση…

# View's submenu of Settings panes.
settings-submenu-settings = Ρυθμίσεις
# View's submenu of themes.
settings-submenu-appearance = Εμφάνιση

# A Settings pane's name, in the nav and after "Settings:" in the palette.
settings-pane-about = Πληροφορίες
settings-pane-general = Γενικά
settings-pane-models = Μοντέλα
# Same as English.
settings-pane-harnesses = Harness
# The panes of environment variables. Not "Environments", so they don't read as the Environments pane of Machines.
settings-pane-variables = Μεταβλητές
# Same as English.
settings-pane-git = Git
settings-pane-appearance = Εμφάνιση
settings-pane-integrations = Ενσωματώσεις
# The app menu's item that opens the Integrations pane.
settings-pane-integrations-menu = Ενσωματώσεις…
# The pane of Machines (Environments).
settings-pane-environments = Περιβάλλοντα
settings-pane-diagnostics = Διαγνωστικά
settings-pane-shortcuts = Συντομεύσεις
settings-pane-experimental = Πειραματικά
settings-pane-secrets = Μυστικά

# The Repository pane that says which Linear and Kaneo issues belong to the repository.
settings-pane-issues = Ζητήματα
settings-pane-scripts = Σενάρια
settings-pane-settings-file = Αρχείο ρυθμίσεων
settings-pane-actions = Ενέργειες
settings-pane-security = Ασφάλεια

# A theme's name. "Match System" follows the operating system's light or dark setting.
settings-theme-system = Σύμφωνα με το σύστημα
settings-theme-light = Φωτεινό
settings-theme-dark = Σκοτεινό

# A refusal, shown in a toast or under the row it is about.
settings-failure-locked = Αυτή η ρύθμιση διαχειρίζεται για εσάς, οπότε δεν μπορεί να αλλάξει εδώ.
settings-failure-invalid = Αυτή η τιμή δεν ισχύει για τη ρύθμιση, γι' αυτό κράτησε την παλιά.
settings-failure-not-writable = Οι πράκτορες δεν μπορούν να αλλάξουν αυτή τη ρύθμιση. Εσείς μπορείτε, από τις Ρυθμίσεις.
settings-failure-config-changed = Το config.json άλλαζε συνεχώς ενώ το Ensemblr το αποθήκευε, οπότε δεν αποθηκεύτηκε τίποτα. Δοκιμάστε ξανά.
# $variable is the name of an environment variable.
settings-failure-root-from-environment = Το { $variable } ορίζει τον ριζικό φάκελο, οπότε δεν μπορεί να αλλάξει εδώ.
settings-failure-unknown-open-target = Αυτή η εφαρμογή δεν υπάρχει πια. Ανανεώστε τη λίστα και διαλέξτε άλλη.
settings-failure-launch-failed = Η εφαρμογή δεν ξεκίνησε.
# $status is the exit status number.
settings-failure-launch-exited = Η εφαρμογή δεν ξεκίνησε: τερμάτισε με κατάσταση { $status }.
settings-failure-preview-stale = Οι ρυθμίσεις άλλαξαν μετά την προεπισκόπηση. Κάντε ξανά προεπισκόπηση του merge.
# $count is the number of conflicts.
settings-failure-merge-conflicted = { $count ->
    [one] Το merge έχει { $count } σύγκρουση, οπότε κανένα αρχείο δεν άλλαξε. Επιλύστε την με το χέρι.
   *[other] Το merge έχει { $count } συγκρούσεις, οπότε κανένα αρχείο δεν άλλαξε. Επιλύστε τις με το χέρι.
}
settings-failure-root-settings-staged = Το settings.toml του έργου έχει staged αλλαγές ή συγκρούσεις, γι' αυτό δεν επαναφέρθηκε.
# $forge is github, gitlab or other: the forge of the owner the repository was created under.
settings-failure-publish-failed = { $forge ->
    [github] Το GitHub δεν δημιούργησε το αποθετήριο, οπότε δεν δημιουργήθηκε τίποτα.
    [gitlab] Το GitLab δεν δημιούργησε το αποθετήριο, οπότε δεν δημιουργήθηκε τίποτα.
   *[other] Ο πάροχος δεν δημιούργησε το αποθετήριο, οπότε δεν δημιουργήθηκε τίποτα.
}

# Why a file wasn't written. $path is the file's path.
settings-write-permission-denied = Το Ensemblr δεν επιτρέπεται να γράψει το { $path }.
settings-write-no-space = Ο δίσκος είναι γεμάτος, οπότε το { $path } δεν γράφτηκε.
settings-write-read-only = Το { $path } βρίσκεται σε δίσκο μόνο για ανάγνωση.
settings-write-other = Το Ensemblr δεν μπόρεσε να γράψει το { $path }. Το αρχείο καταγραφής λέει γιατί.

# Why a folder can't be the root.
settings-root-relative = Επιλέξτε τον φάκελο με την πλήρη διαδρομή του.
settings-root-not-a-directory = Αυτό είναι αρχείο, όχι φάκελος.
settings-root-not-writable = Το Ensemblr δεν μπορεί να γράψει σε αυτόν τον φάκελο.
# $entries is the number of other items in the folder.
settings-root-unmanaged-content = { $entries ->
    [one] Αυτός ο φάκελος περιέχει ήδη { $entries } άλλο στοιχείο. Επιλέξτε κενό φάκελο ή έναν που χρησιμοποίησε ήδη το Ensemblr.
   *[other] Αυτός ο φάκελος περιέχει ήδη { $entries } άλλα στοιχεία. Επιλέξτε κενό φάκελο ή έναν που χρησιμοποίησε ήδη το Ensemblr.
}
settings-root-forbidden = Αυτός ο φάκελος ανήκει σε άλλη εφαρμογή, όπως το Concierge. Επιλέξτε διαφορετικό.

# A notice: why a new Project wasn't published to GitHub.
settings-notice-publish-gh-missing = Το έργο μένει προς το παρόν σε αυτόν τον υπολογιστή: το gh δεν είναι εγκατεστημένο.
settings-notice-publish-gh-signed-out = Το έργο μένει προς το παρόν σε αυτόν τον υπολογιστή: το gh δεν είναι συνδεδεμένο.
# A notice: why a new Project wasn't published to GitLab.
settings-notice-publish-glab-missing = Το έργο μένει προς το παρόν σε αυτόν τον υπολογιστή: το glab δεν είναι εγκατεστημένο.
settings-notice-publish-glab-signed-out = Το έργο μένει προς το παρόν σε αυτόν τον υπολογιστή: το glab δεν είναι συνδεδεμένο.
settings-notice-publish-owner-refused = Το έργο μένει προς το παρόν σε αυτόν τον υπολογιστή: αυτός ο κάτοχος δεν δέχεται νέα αποθετήρια.
# $forge is github, gitlab or other: the forge of the owner the repository was created under.
settings-notice-publish-failed = { $forge ->
    [github] Το έργο μένει προς το παρόν σε αυτόν τον υπολογιστή: το GitHub αρνήθηκε να το δημιουργήσει.
    [gitlab] Το έργο μένει προς το παρόν σε αυτόν τον υπολογιστή: η δημοσίευση στο GitLab δεν ολοκληρώθηκε. Το αποθετήριο μπορεί να υπάρχει ήδη εκεί· ελέγξτε το πριν δοκιμάσετε ξανά.
   *[other] Το έργο μένει προς το παρόν σε αυτόν τον υπολογιστή: ο πάροχος αρνήθηκε να το δημιουργήσει.
}
# A notice after the root moved. $count is the number of repositories in the new root's repos folder that aren't Projects yet.
settings-notice-unregistered-clones = { $count ->
    [one] Ένα αποθετήριο στον φάκελο repos της νέας ρίζας δεν είναι ακόμη έργο. Χρησιμοποιήστε το «Άνοιγμα έργου…» για να το προσθέσετε.
   *[other] { $count } αποθετήρια στον φάκελο repos της νέας ρίζας δεν είναι ακόμη έργα. Χρησιμοποιήστε το «Άνοιγμα έργου…» για να τα προσθέσετε.
}
# Open repository's title.
settings-open-title = Άνοιγμα αποθετηρίου
# The label above its address field.
settings-open-address = Διεύθυνση αποθετηρίου
# Its address field's placeholder. Say that owner/name, a group path, a host path or any git URL all work.
settings-open-filter = Αναζήτηση αποθετηρίων ή επικόλληση διεύθυνσης
# The label above its list, which holds the repositories of every forge the user is signed in to.
settings-open-recent = Τα αποθετήριά σας
# What the list says while the forges answer.
settings-open-loading = Φόρτωση των αποθετηρίων σας…
# What the list says when nothing matches the address.
settings-open-no-results = Κανένα αποθετήριο δεν ταιριάζει. Επικολλήστε μια διεύθυνση για να το κλωνοποιήσετε.

## Open GitLab project and Quick start's forge choice (phase 28).

# The pill of a project only the host's signed-in users see. Keep it short.
settings-gitlab-internal = Εσωτερικό
# What the list says when the user isn't signed in to any forge. Calm, never an error: gh and glab are the tools.
settings-open-signed-out = Συνδεθείτε με το gh ή το glab για να δείτε τα αποθετήριά σας. Μπορείτε και να επικολλήσετε μια διεύθυνση για να κλωνοποιήσετε.
# Quick start: the label above the owner select, which lists the owners of every forge the user is signed in to.
settings-quick-start-owner = Κάτοχος
# Same as English.
settings-forge-mark = { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] Git
} · { $host }
# The owner select while a forge is asked for its owners. $forge is `github` or `gitlab`.
settings-quick-start-loading = { $forge ->
    [gitlab] Ζητούνται από το GitLab οι ομάδες σας…
   *[github] Ζητούνται από το GitHub οι λογαριασμοί σας…
}
# The owner select's only choice when no forge is signed in.
settings-quick-start-this-computer = Μόνο αυτός ο υπολογιστής
# Quick start's note under it. Neither forge is signed in; `gh` and `glab` are the commands.
settings-quick-start-local-only = Συνδεθείτε με το gh ή το glab και η Γρήγορη εκκίνηση μπορεί να δημοσιεύσει και το έργο.
# A GitLab namespace the user owns, among the owners. $path is the namespace.
settings-quick-start-gitlab-you = { $path } (εσείς)
settings-command-open-repo-automations = Αυτοματισμοί αποθετηρίου…

# A Settings page: what agents remember.
settings-pane-memory = Μνήμη
