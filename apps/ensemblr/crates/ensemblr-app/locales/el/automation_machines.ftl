## Every word about the Machines that run a Fleet's automations (ADR 0276, 0316): the Default Machine card of You → Automations, Runs on of Repository → Automations and their dialogs.

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = Θέλει ενημέρωση

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = Μη προσβάσιμο

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = Σύνδεση

# The limit picker's first choice.
automation-machines-limit-as-set = Το όριο κάθε ανάληψης

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = Το { $machine } δεν είναι προσβάσιμο.
automation-machines-held-connecting = Γίνεται σύνδεση με το { $machine }.

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = Αυτό το αποθετήριο δεν υπάρχει στο { $machine }.

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = Το { $machine } χρειάζεται ενημέρωση.

# In "Copy settings to…".
automation-machines-copy-note = Ποιοι αυτοματισμοί είναι ενεργοί και ποιο μηχάνημα τους εκτελεί δεν αλλάζει.

# The Fleet's card.
runs-on-title = Προεπιλεγμένο μηχάνημα

# Under it.
runs-on-body = Εκτελεί τους αυτοματισμούς κάθε αποθετηρίου που δεν έχει δικό του μηχάνημα. Όταν είναι κλειστό, δεν εκτελούνται.

# Over the repositories with a Machine of their own, under the default.
runs-on-except = Εκτός από

# One of them. $repository is its name, $machine the Machine that runs it.
runs-on-exception = { $repository } στο { $machine }

# One of them whose own Machine left the Fleet, a button that opens its page. $repository is its name.
runs-on-exception-removed = { $repository }: επιλέξτε μηχάνημα

# What a sentence calls the repositories without a git remote.
automation-machines-no-remote-repository = ένα αποθετήριο χωρίς git remote

# While a Machine hasn't stopped work of another repository that takes the same issues. $machine is it.
runs-on-waiting-shared = Περιμένει να σταματήσει το { $machine } τη δουλειά του σε ζητήματα που μοιράζεται αυτό το αποθετήριο.

# The same when it can't be reached.
runs-on-waiting-shared-unreachable = Περιμένει να σταματήσει το { $machine } τη δουλειά του σε ζητήματα που μοιράζεται αυτό το αποθετήριο. Δεν είναι προσβάσιμο.

# The same when it runs another Ensemblr version.
runs-on-waiting-shared-older = Περιμένει να σταματήσει το { $machine } τη δουλειά του σε ζητήματα που μοιράζεται αυτό το αποθετήριο. Χρειάζεται ενημέρωση.

# The picker while nothing is chosen.
runs-on-choose = Επιλογή μηχανήματος

# An alert while automations were on and nothing is chosen.
runs-on-stopped = Οι αυτοματισμοί σας σταμάτησαν. Επιλέξτε το μηχάνημα που τους εκτελεί.

# An alert while a reachable Machine hasn't stopped. $machine is it.
runs-on-waiting = Περιμένει να σταματήσει το { $machine }. Η δουλειά που ξεκίνησε εκεί ολοκληρώνεται.

# The same when it can't be reached.
runs-on-waiting-unreachable = Περιμένει να σταματήσει το { $machine }. Δεν είναι προσβάσιμο.
runs-on-waiting-older = Περιμένει να σταματήσει το { $machine }. Χρειάζεται ενημέρωση.

# Stops waiting for an unreachable Machine.
runs-on-give-up = Διακοπή αναμονής

# An alert about a member on another version. $machine is it.
runs-on-older = Το { $machine } τρέχει άλλη έκδοση του Ensemblr. Μέχρι να ενημερωθεί, μπορεί ακόμα να εκτελεί όσα ενεργοποιήθηκαν εκεί.

# Opens the four limits.
runs-on-limits = Όρια αυτής της επιλογής

# A limit of the one-Machine rule.
runs-on-limit-removed = Ένα μηχάνημα που αφαιρέσατε ή παρατήσατε ξεκινά εκτελέσεις μέχρι να το μάθει. Ό,τι έχει ήδη ξεκινήσει ολοκληρώνεται.

# A limit of the one-Machine rule.
runs-on-limit-apart = Μηχανήματα που δεν έχουν συναντηθεί εκτελούν μόνα τους και ολοκληρώνουν ό,τι έτρεχε όταν συναντηθούν. Δύο επιλογές σε μηχανήματα που δεν φτάνουν το ένα το άλλο μπορούν να εκτελούν και οι δύο μέχρι να συναντηθούν.

# A limit of the one-Machine rule.
runs-on-limit-again = Μετά από μεταφορά, ένα ζήτημα που είναι ξανά έτοιμο ή μια Session που συνεχίζετε στο παλιό μηχάνημα μπορεί να οδηγήσει σε δεύτερη εκκίνηση.

# A limit of the one-Machine rule.
runs-on-limit-backup = Ένα μηχάνημα που αποκαταστάθηκε από παλιό αντίγραφο ασφαλείας μπορεί να νομίζει ότι είναι ακόμα επιλεγμένο μέχρι να φτάσει το Fleet.

# The question's title. $machine is the one given up on.
give-up-title = Διακοπή αναμονής για το { $machine };

# Its body. $selected stops waiting for it.
give-up-body = Κάντε το αν δεν πρόκειται να επιστρέψει. Το { $selected } δεν θα περιμένει πλέον να σταματήσει.
give-up-body-alone = Κάντε το αν δεν πρόκειται να επιστρέψει. Το Fleet σας δεν θα περιμένει πλέον να σταματήσει.

# After it, a paragraph of its own: what a Machine that is still on does. $machine is it.
give-up-still-on = Αν το { $machine } είναι ακόμα ανοιχτό κάπου, μπορεί να ξεκινά αυτοματισμούς μέχρι να φτάσει ξανά το Fleet σας. Ό,τι έχει ήδη ξεκινήσει ολοκληρώνεται.

# Its button.
give-up-ok = Διακοπή αναμονής

# Members that can't be reached now. $machines are their names.
give-up-unreachable = Το { $machines } δεν είναι προσβάσιμο τώρα και θα το μάθει αργότερα. Μην επιλέξετε στο μεταξύ άλλο μηχάνημα εκεί.

# Added to the removal of the selected Machine.
give-up-remove-selected = Οι αυτοματισμοί σταματούν μέχρι να επιλέξετε άλλο μηχάνημα.

# Added to the removal of a Machine that repositories chose for themselves. $repositories are their names.
give-up-remove-repositories = Οι αυτοματισμοί των αποθετηρίων { $repositories } σταματούν μέχρι να επιλέξετε άλλο μηχάνημα για αυτά.

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = Να εκτελούνται οι αυτοματισμοί στο { $machine };

# Its first sentence on a move. $machine runs them now.
choose-machine-move = { $count ->
        [one] Το { $machine } ολοκληρώνει τη δουλειά που έχει ήδη ξεκινήσει για: { $repositories }. Τα άλλα αποθετήριά σας μένουν εκεί που είναι.
       *[other] Τα { $machine } ολοκληρώνουν τη δουλειά που έχουν ήδη ξεκινήσει για: { $repositories }. Τα άλλα αποθετήριά σας μένουν εκεί που είναι.
    }

# The title for repositories with a choice of their own. $repository is their names.
choose-machine-title-repository = Να εκτελείται το { $repository } στο { $machine };

# The title when they go by the default again. $machine runs the default.
choose-machine-title-follow = Να εκτελείται το { $repository } στο προεπιλεγμένο μηχάνημα, το { $machine };

# The first sentence when the repository keeps its Machine and stops following the default.
choose-machine-stays = Το { $repository } μένει στο { $machine } όταν αλλάζει η προεπιλογή.

# The first sentence when a repository follows the default on the Machine it has.
choose-machine-follows = Το { $repository } ακολουθεί από εδώ και πέρα την προεπιλογή.

# The first sentence for a repository that no Machine ran yet.
choose-machine-first-repository = Από εκεί και πέρα κανένα άλλο μηχάνημα του Fleet σας δεν εκτελεί το { $repository }.

# Under the default's choice: a repository that keeps its own Machine.
choose-machine-stays-own = Το { $repository } μένει στο { $machine }, το δικό του μηχάνημα.

# The same for a repository whose own Machine left the Fleet.
choose-machine-stays-removed = Το { $repository } μένει σταματημένο μέχρι να επιλέξετε άλλο μηχάνημα για αυτό.

# The chosen Machine has no clone of the repository.
choose-machine-not-cloned = { $count ->
        [one] Το { $repository } δεν υπάρχει στο { $machine }, οπότε οι αυτοματισμοί του δεν εκτελούνται μέχρι να δημιουργήσετε εκεί χώρο εργασίας.
       *[other] Τα { $repository } δεν υπάρχουν στο { $machine }, οπότε οι αυτοματισμοί τους δεν εκτελούνται μέχρι να δημιουργήσετε εκεί χώρο εργασίας για το καθένα.
    }

# The chosen Machine has the repository, which declares nothing.
choose-machine-empty-repository = Το { $repository } δεν δηλώνει ακόμη κανέναν αυτοματισμό στο { $machine }.

# Why the choice is refused. $first and $second are repositories. $source is the kind of what they share and $name its name.
choose-machine-shared = { $source ->
        [linear-team] Τα { $first } και { $second } παίρνουν ζητήματα από την ίδια ομάδα Linear, { $name }. Πρέπει να εκτελούνται σε ένα μηχάνημα.
        [linear-project] Τα { $first } και { $second } παίρνουν ζητήματα από το ίδιο έργο Linear, { $name }. Πρέπει να εκτελούνται σε ένα μηχάνημα.
        [kaneo] Τα { $first } και { $second } παίρνουν ζητήματα από το ίδιο έργο Kaneo, { $name }. Πρέπει να εκτελούνται σε ένα μηχάνημα.
       *[forge] Τα { $first } και { $second } παίρνουν και τα δύο ζητήματα από το { $name }. Πρέπει να εκτελούνται σε ένα μηχάνημα.
    }

# The other ways out. Issues is the Repository page of that name.
choose-machine-shared-fix = Επιλέξτε το { $machine } και για το { $second }, ή αλλάξτε τις συνδέσεις του στα Ζητήματα.

# The button that moves the repositories that share issues together. $count is how many they are.
choose-machine-run-together = { $count ->
        [2] Εκτέλεση και των δύο στο { $machine }
       *[other] Εκτέλεση όλων στο { $machine }
    }

# The button that opens a repository's Issues page.
choose-machine-issues-of = Ζητήματα του { $repository }

# Its first sentence on a first choice.
choose-machine-first = Από εκεί και πέρα κανένα άλλο μηχάνημα του Fleet σας δεν εκτελεί αυτοματισμούς.

# Over the list of automations.
choose-machine-turn-on = Ενεργοποίηση εκεί

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = Ζητήματα με σήμανση { $marker }

# The button. $machine is the one chosen.
choose-machine-ok = Εκτέλεση στο { $machine }

# The button while it works.
choose-machine-working = Ενεργοποίηση…

# While the automations are read. $machine is the one chosen.
choose-machine-reading = Ανάγνωση όσων μπορεί να εκτελέσει το { $machine }…

# The Machine declares none. $machine is it.
choose-machine-empty = Κανένα αποθετήριο στο { $machine } δεν δηλώνει ακόμα αυτοματισμό.

# The automations couldn't be read. $machine is it.
choose-machine-failed = Δεν ήταν δυνατή η ανάγνωση των αυτοματισμών του { $machine }.
choose-machine-selected-unread = Δεν ήταν δυνατή η ανάγνωση του τι εκτελείται τώρα στο { $machine }.

# An automation changed while the dialog was open. $name is the automation.
choose-machine-changed = Το { $name } άλλαξε ενώ κοιτούσατε. Ελέγξτε το ξανά.
# When the default or a repository's Machine changed under the dialog.
choose-machine-stale = Το πού εκτελούνται οι αυτοματισμοί άλλαξε αφού ανοίξατε αυτό το παράθυρο, οπότε δεν άλλαξε τίποτα άλλο. Κλείστε το και επιλέξτε ξανά.
# After a refusal, when some switches were turned before it. $names are automations.
choose-machine-switched = Αυτοί οι διακόπτες στο { $machine } είχαν ήδη αλλάξει: { $names }.
choose-machine-move-default = { $count ->
        [one] Το { $machine } ολοκληρώνει τη δουλειά που έχει ήδη ξεκινήσει.
       *[other] Τα { $machine } ολοκληρώνουν τη δουλειά που έχουν ήδη ξεκινήσει.
    }
choose-machine-moves = { $count ->
        [one] Μετακινείται το { $repositories }.
       *[other] Μετακινούνται τα αποθετήρια: { $repositories }.
    }
