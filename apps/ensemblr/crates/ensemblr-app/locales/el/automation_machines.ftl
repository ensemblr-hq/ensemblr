## Every word about the one Machine that runs a Fleet's automations (ADR 0276): Repository → Scripts, Settings → Environments, the dialogs and the notices.

# The section of Repository → Scripts.
automation-machines-title = Πού εκτελούνται οι αυτοματισμοί

# Opens the Fleet section of Settings.
automation-machines-change = Αλλαγή

# Opens the Fleet section while no Machine is chosen.
automation-machines-choose = Επιλογή μηχανήματος

# Over the rows. $machine is the selected Machine.
automation-machines-line-runs = Οι αυτοματισμοί εκτελούνται στο { $machine }, για όλα τα αποθετήρια.

# Over the rows while the selected Machine waits. $machine is that one, $stopping the names it waits for, $count how many.
automation-machines-line-moving = { $count ->
    [one] Οι αυτοματισμοί μεταφέρονται στο { $machine } μόλις σταματήσει το { $stopping }. Η δουλειά που ξεκίνησε εκεί ολοκληρώνεται.
   *[other] Οι αυτοματισμοί μεταφέρονται στο { $machine } μόλις σταματήσουν τα { $stopping }. Η δουλειά που ξεκίνησε εκεί ολοκληρώνεται.
}

# Over the rows while nothing is chosen.
automation-machines-line-none = Δεν έχει επιλεγεί μηχάνημα, οπότε δεν εκτελείται κανένας αυτοματισμός.

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = Θέλει ενημέρωση

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = Μη προσβάσιμο

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = Σύνδεση

# A row's pill: the selected Machine lacks the repository.
automation-machines-state-no-repository = Χωρίς αποθετήριο

# A row's pill: the Machine finishes its work before another takes over.
automation-machines-state-stopping = Σταματά

# A row's pill: the selected Machine waits for another to stop.
automation-machines-state-waiting = Σε αναμονή

# A row's pill: the selected Machine hasn't asked its Fleet yet.
automation-machines-state-checking = Ελέγχει

# Under a row of another version.
automation-machines-note-older = Μέχρι να ενημερωθεί, μπορεί ακόμα να εκτελεί όσα ενεργοποιήθηκαν εκεί.

# Under the selected Machine's row while it can't be reached.
automation-machines-note-nothing-runs = Τίποτα δεν εκτελείται μέχρι να επιστρέψει.

# Under an unreachable Machine that hasn't stopped. $machine is the selected one.
automation-machines-note-waits = Το { $machine } το περιμένει.

# Under the selected Machine's row when it lacks the repository.
automation-machines-note-no-repository = Αυτό το αποθετήριο δεν υπάρχει εκεί. Δημιουργήστε εκεί ένα Workspace για να το κλωνοποιήσετε.

# Under a row that is stopping. $machine takes over.
automation-machines-note-stopping = Δεν ξεκινά τίποτα νέο. Το { $machine } αναλαμβάνει όταν τελειώσει η δουλειά του.

# Under the selected Machine's row while it waits. $stopping are the names.
automation-machines-note-waiting = Περιμένει να σταματήσει το { $stopping }.

# Under the selected Machine's row just after it started or woke.
automation-machines-note-checking = Πρώτα ρωτά το Fleet και μετά ξεκινά.

# Under a Machine reached over SSH only.
automation-machines-outside = Εκτός του Fleet σας: εκτελεί όσα είναι ενεργοποιημένα εκεί, όποιο μηχάνημα κι αν επιλέξετε.

# Over the pane of a Machine outside the Fleet. $machine is it, $selected the selected Machine.
automation-machines-outside-selected = Το { $machine } δεν είναι στο Fleet σας, οπότε μπορεί να εκτελεί τους ίδιους αυτοματισμούς με το { $selected }.

# The same while nothing is selected. $machine is it.
automation-machines-outside-alone = Το { $machine } δεν είναι στο Fleet σας, οπότε εκτελεί από μόνο του όσα ενεργοποιείτε εδώ.

# A Machine lacks a tracker account. $tracker is Linear or Kaneo.
automation-machines-lacks-tracker = Δεν έχει γίνει σύνδεση στο { $tracker } εκεί. Συνδέστε το στις Ρυθμίσεις, Ενσωματώσεις.

# A Machine lacks a forge sign-in. $forge is GitHub or GitLab; the command follows.
automation-machines-lacks-forge = Χρειάζεται σύνδεση στο { $forge } για να αναλαμβάνει issues.

# The label of a Machine's limit picker.
automation-machines-limit-label = Ταυτόχρονα

# The limit picker's first choice.
automation-machines-limit-as-set = Όπως ορίζεται

# What the first choice means.
automation-machines-limit-as-set-detail = Ό,τι λέει κάθε αποθετήριο

# Under the rows.
automation-machines-limit-hint = Ταυτόχρονα: σε πόσα issues ενός αποθετηρίου δουλεύει ένα μηχάνημα. Ισχύει για όλα τα αποθετήρια εκεί και δεν αλλάζει κανένα αρχείο.

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = Το { $machine } δεν είναι προσβάσιμο.
automation-machines-held-connecting = Γίνεται σύνδεση με το { $machine }.

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = Αυτό το αποθετήριο δεν υπάρχει στο { $machine }.

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = Το { $machine } χρειάζεται ενημέρωση.

# The notice shown once after the upgrade.
automation-machines-notice = Οι αυτοματισμοί σας σταμάτησαν: ένα Fleet τους εκτελεί πλέον σε ένα μόνο μηχάνημα.

# The notice's button.
automation-machines-notice-button = Επιλογή μηχανήματος

# In "Copy settings to…".
automation-machines-copy-note = Ποιοι αυτοματισμοί είναι ενεργοί και ποιο μηχάνημα τους εκτελεί δεν αλλάζει.

# The Fleet's card.
runs-on-title = Οι αυτοματισμοί εκτελούνται στο

# Under it.
runs-on-body = Μόνο αυτό το μηχάνημα εκτελεί αυτοματισμούς και αναλαμβάνει issues, για όλα τα αποθετήρια. Όταν είναι κλειστό, τίποτα δεν εκτελείται.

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
runs-on-give-up = Δεν θα επιστρέψει

# An alert about a member on another version. $machine is it.
runs-on-older = Το { $machine } τρέχει άλλη έκδοση του Ensemblr και μπορεί ακόμα να εκτελεί όσα ενεργοποιήθηκαν εκεί. Ο κανόνας ισχύει μόλις ενημερωθεί.

# Opens the four limits.
runs-on-limits = Όρια αυτής της επιλογής

# A limit of the one-Machine rule.
runs-on-limit-removed = Ένα μηχάνημα που αφαιρέσατε ή παρατήσατε ξεκινά εκτελέσεις μέχρι να το μάθει. Ό,τι έχει ήδη ξεκινήσει ολοκληρώνεται.

# A limit of the one-Machine rule.
runs-on-limit-apart = Μηχανήματα που δεν έχουν συναντηθεί εκτελούν μόνα τους και ολοκληρώνουν ό,τι έτρεχε όταν συναντηθούν. Δύο επιλογές σε μηχανήματα που δεν φτάνουν το ένα το άλλο μπορούν να εκτελούν και οι δύο μέχρι να συναντηθούν.

# A limit of the one-Machine rule.
runs-on-limit-again = Μετά από μεταφορά, ένα issue που είναι ξανά έτοιμο ή μια Session που συνεχίζετε στο παλιό μηχάνημα μπορεί να οδηγήσει σε δεύτερη εκκίνηση.

# A limit of the one-Machine rule.
runs-on-limit-backup = Ένα μηχάνημα που αποκαταστάθηκε από παλιό αντίγραφο ασφαλείας μπορεί να νομίζει ότι είναι ακόμα επιλεγμένο μέχρι να φτάσει το Fleet.

# The question's title. $machine is the one given up on.
give-up-title = Το { $machine } δεν θα επιστρέψει;

# Its body. $selected stops waiting for $machine.
give-up-body = Το { $selected } σταματά να το περιμένει. Αν το { $machine } είναι ακόμα ανοιχτό κάπου, μπορεί κι αυτό να ξεκινά αυτοματισμούς μέχρι να φτάσει ξανά το Fleet σας. Ό,τι έχει ήδη ξεκινήσει ολοκληρώνεται.
give-up-body-alone = Το Fleet σας σταματά να το περιμένει. Αν το { $machine } είναι ακόμα ανοιχτό κάπου, μπορεί κι αυτό να ξεκινά αυτοματισμούς μέχρι να φτάσει ξανά το Fleet σας. Ό,τι έχει ήδη ξεκινήσει ολοκληρώνεται.

# Its button.
give-up-ok = Να μην το περιμένει άλλο

# Members that can't be reached now. $machines are their names.
give-up-unreachable = Το { $machines } δεν είναι προσβάσιμο τώρα και θα το μάθει αργότερα. Μην επιλέξετε στο μεταξύ άλλο μηχάνημα εκεί.

# Added to the removal of the selected Machine. $machine is it.
give-up-remove-selected = Οι αυτοματισμοί εκτελούνται σε αυτό και σταματούν μέχρι να επιλέξετε άλλο μηχάνημα. Αν το { $machine } είναι ακόμα ανοιχτό κάπου, μπορεί να τους ξεκινά μέχρι να φτάσει ξανά το Fleet σας. Ό,τι έχει ήδη ξεκινήσει ολοκληρώνεται.

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = Να εκτελούνται οι αυτοματισμοί στο { $machine };

# Its first sentence on a move. $machine runs them now.
choose-machine-move = Πρώτα σταματά το { $machine }. Η δουλειά που ξεκίνησε εκεί ολοκληρώνεται.

# Its first sentence on a first choice.
choose-machine-first = Από εκεί και πέρα κανένα άλλο μηχάνημα του Fleet σας δεν εκτελεί αυτοματισμούς.

# Over the list of automations.
choose-machine-turn-on = Ενεργοποίηση εκεί

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = Issues με { $marker }

# Repositories the chosen Machine doesn't have. $machine is it, $repositories their names.
choose-machine-missing = Δεν υπάρχουν στο { $machine }: { $repositories }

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
