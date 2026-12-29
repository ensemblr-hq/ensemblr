automations-page-add = Προσθήκη
automations-page-add-pickup = Ανάληψη ζητημάτων…
automations-page-add-command = Προγραμματισμένη εντολή…
automations-page-add-pickup-button = Προσθήκη ανάληψης
automations-page-add-command-button = Προσθήκη προγραμματισμένης εντολής
automations-page-add-own = Ή προσθέστε δικά σας
automations-page-factory = Ρύθμιση του factory
automations-page-add-factory = Ρύθμιση του factory
automations-page-factory-button = Ρύθμιση
automations-page-factory-body = Οι πράκτορες ταξινομούν τα ζητήματά σας και ανοίγουν ένα pull request για καθένα που είναι έτοιμο. Η ρύθμιση ανοίγει μια συνομιλία σε νέο χώρο εργασίας με το μήνυμα έτοιμο: στείλτε το, κάντε merge τον κλάδο και μετά ενεργοποιήστε εδώ τις αναλήψεις.
automations-page-creating = Δημιουργία χώρου εργασίας…
automations-page-runs-on = Εκτελείται σε
automations-page-use-default = Χρήση της προεπιλογής ({ $machine })
automations-page-not-cloned-there = Δεν έχει κλωνοποιηθεί εκεί
automations-page-change-default = Αλλαγή προεπιλογής…
automations-page-line-follows = Το προεπιλεγμένο μηχάνημά σας. Επιλέξτε άλλο μόνο για αυτό το αποθετήριο.
automations-page-line-own = Επιλέχθηκε μόνο για αυτό το αποθετήριο. Η προεπιλογή σας είναι το { $machine }.
automations-page-line-own-alone = Επιλέχθηκε μόνο για αυτό το αποθετήριο.
automations-page-line-no-remote = Χωρίς git remote, αυτό το αποθετήριο χρησιμοποιεί πάντα την προεπιλογή.
automations-page-line-no-remote-elsewhere = Χωρίς git remote, αυτό το αποθετήριο χρησιμοποιεί πάντα την προεπιλογή. Το { $machine } δεν το έχει, οπότε δεν εκτελείται τίποτα.
automations-page-line-same-issues = Τα { $first } και { $second } παίρνουν τα ίδια ζητήματα, αλλά το { $second } εκτελείται στο { $machine }. Τίποτα νέο δεν ξεκινά μέχρι να εκτελούνται και τα δύο στο ίδιο μηχάνημα.
automations-page-line-stopping-shared = { $count ->
        [one] Ξεκινά στο { $to } μόλις το { $from } ολοκληρώσει τη δουλειά του σε ζητήματα που μοιράζεται αυτό το αποθετήριο.
       *[other] Ξεκινά στο { $to } μόλις τα { $from } ολοκληρώσουν τη δουλειά τους σε ζητήματα που μοιράζεται αυτό το αποθετήριο.
    }
automations-page-line-no-fleet = Εκτελείται σε αυτό το μηχάνημα.
automations-page-line-outside = Το { $machine } δεν ανήκει στο Fleet σας. Εκτελεί ό,τι ενεργοποιείτε εδώ, ό,τι κι αν επιλέξετε για τα άλλα.
automations-page-line-none = Δεν έχει επιλεγεί μηχάνημα, οπότε δεν εκτελείται τίποτα.

# Under Runs on: the Machine the user chose for this repository alone was removed from the Fleet.
automations-page-line-removed = Το μηχάνημα που επιλέξατε για αυτό το αποθετήριο δεν ανήκει πια στο Fleet σας. Επιλέξτε άλλο.
automations-page-line-unreachable = Το { $machine } δεν είναι προσβάσιμο. Ίσως εκτελεί ακόμη αυτοματισμούς.
automations-page-line-outdated = Το { $machine } χρειάζεται ενημέρωση του Ensemblr για να το εκτελέσει.
automations-page-line-stopping = { $count ->
        [one] Ξεκινά στο { $to } όταν το { $from } τελειώσει τη δουλειά του εδώ.
       *[other] Ξεκινά στο { $to } όταν τα { $from } τελειώσουν τη δουλειά τους εδώ.
    }
automations-page-line-asking = Το { $machine } ρωτά πρώτα το Fleet και μετά ξεκινά.
automations-page-line-not-cloned = Το αποθετήριο δεν υπάρχει στο { $machine }. Δημιουργήστε εκεί χώρο εργασίας για να κλωνοποιηθεί.
automations-page-new-workspace = Νέος χώρος εργασίας
automations-page-issues-from = Ζητήματα από
automations-page-edit-in-issues = Επεξεργασία στα Ζητήματα
# Same as English.
automations-page-source = { $names } · { $tracker }
automations-page-pickups = Αναλήψεις ζητημάτων
automations-page-commands = Προγραμματισμένες εντολές
automations-page-marked = Ζητήματα με σήμανση { $marker }
automations-page-not-merged = Χωρίς merge. Κάντε commit και merge το { $workspace } και ενεργοποιήστε.
automations-page-open = Άνοιγμα { $workspace }
automations-page-off = Ανενεργό. Ενεργοποιήστε για εκτέλεση.
automations-page-off-no-machine = Ανενεργό. Επιλέξτε πρώτα μηχάνημα.
automations-page-off-connecting = Ανενεργό. Σύνδεση με { $machine }.
automations-page-off-unreachable = Ανενεργό.
automations-page-off-outdated = Ανενεργό. Το { $machine } χρειάζεται ενημέρωση.
automations-page-off-not-cloned = Ανενεργό. Το αποθετήριο δεν υπάρχει στο { $machine }.
automations-page-command-changed = Η εντολή άλλαξε. Ελέγξτε την και ενεργοποιήστε.
automations-page-prompt-changed = Άλλαξε η κατάσταση ή το prompt. Ελέγξτε και ενεργοποιήστε.
automations-page-links-changed = Οι συνδέσεις ζητημάτων άλλαξαν. Ελέγξτε τις παραπάνω και ενεργοποιήστε.
automations-page-repository-changed = Το αποθετήριο άλλαξε. Ελέγξτε και ενεργοποιήστε.
automations-page-no-machine = Δεν έχει επιλεγεί μηχάνημα.
automations-page-connecting = Σύνδεση με { $machine }.
automations-page-unreachable = Το { $machine } δεν είναι προσβάσιμο.
automations-page-outdated = Το { $machine } χρειάζεται ενημέρωση.
automations-page-waiting = Αναμονή για διακοπή: { $machines }.
automations-page-held = Σε αναμονή: δείτε «Εκτελείται σε».
automations-page-not-cloned = Το αποθετήριο δεν υπάρχει στο { $machine }.
automations-page-signed-out = Το { $machine } δεν έχει συνδεθεί στο { $tracker }.
automations-page-signed-out-command = Το { $machine } δεν έχει συνδεθεί στο { $tracker }. Εκτελέστε αυτό στο { $machine }:
automations-page-connect = Σύνδεση { $tracker }
automations-page-cli-missing = Το { $cli } δεν είναι εγκατεστημένο στο { $machine }.
automations-page-install-cli = Εγκατάσταση { $cli }
automations-page-no-source = Δεν υπάρχουν ζητήματα: τίποτα δεν έχει συνδεθεί.
automations-page-link-issues = Σύνδεση ζητημάτων
automations-page-unknown-marker = Καμία κατάσταση ή ετικέτα δεν λέγεται { $marker }.
automations-page-failed = Απέτυχε πριν από { $ago }.
automations-page-failed-exit = Απέτυχε πριν από { $ago }: έξοδος { $code }.
automations-page-failed-reason = Απέτυχε πριν από { $ago }: { $reason }
automations-page-running = Εκτελείται εδώ και { $span }.
automations-page-started = Πριν από { $ago }: { $count ->
    [one] ξεκίνησε { $count }
   *[other] ξεκίνησαν { $count }
}
automations-page-none-ready = Πριν από { $ago }: κανένα έτοιμο ζήτημα
automations-page-checked = Πριν από { $ago }: έλεγχος για αρχειοθέτηση
automations-page-next = Επόμενη σε { $span }
automations-page-edit = Επεξεργασία…
automations-page-show-run = Εμφάνιση εκτέλεσης
automations-page-runs = Εκτελέσεις…
automations-page-took = Διήρκεσε { $span }
automations-page-remove-body = Θα αφαιρεθεί από το settings.toml του { $workspace }. Εκτελείται μέχρι να γίνει merge αυτός ο κλάδος.
automations-page-remove-body-new = Θα αφαιρεθεί από το settings.toml σε νέο χώρο εργασίας. Εκτελείται μέχρι να γίνει merge αυτός ο κλάδος.
automations-page-form-command-title = Προσθήκη προγραμματισμένης εντολής
automations-page-form-command = Εντολή
automations-page-form-timeout = Διακοπή μετά από
automations-page-form-save-in = Αποθήκευση σε
automations-page-form-new-workspace = Νέος χώρος εργασίας
automations-page-form-next = Έπειτα: κάντε commit και merge τον κλάδο και ενεργοποιήστε εδώ.
automations-page-form-next-in = Έπειτα: κάντε commit και merge το { $workspace } και ενεργοποιήστε εδώ.
automations-page-form-again = Έπειτα: κάντε commit και merge τον κλάδο και ενεργοποιήστε ξανά εδώ. Ως τότε μένει ανενεργό.
automations-page-form-again-in = Έπειτα: κάντε commit και merge το { $workspace } και ενεργοποιήστε ξανά εδώ. Ως τότε μένει ανενεργό.
automations-page-problem-command = Γράψτε μια εντολή.
automations-page-problem-timeout = Γράψτε ακέραιο και s, m ή h, π.χ. 1h.
automations-page-busy = Δημιουργείται χώρος εργασίας αυτού του αποθετηρίου. Δοκιμάστε ξανά σε λίγο.
# In Edit, when the merged block changed under the dialog.
automations-page-form-base-changed = Το { $name } άλλαξε στον βασικό κλάδο αφού ανοίξατε αυτό το παράθυρο. Δεν αποθηκεύτηκε τίποτα. Αποθηκεύστε ξανά για να αντικαταστήσετε την αλλαγή με τη δική σας έκδοση.
# In Edit, when the Workspace saved in holds neither the merged block nor the one shown.
automations-page-form-other-block = Το { $workspace } έχει άλλη έκδοση του { $name }. Δεν αποθηκεύτηκε τίποτα. Αποθηκεύστε σε «Νέος χώρος εργασίας».
# After Remove or Keep, when its Workspace went meanwhile.
automations-page-target-gone = Το { $workspace } αρχειοθετήθηκε ή αφαιρέθηκε, οπότε δεν άλλαξε τίποτα.
automations-page-at-once = Ζητήματα ταυτόχρονα
automations-page-at-once-line = Σε πόσα ζητήματα ενός αποθετηρίου δουλεύει ένα μηχάνημα.
automations-page-repositories = Αποθετήρια
automations-page-cant-run = Δεν μπορεί να εκτελεστεί. { $cause }
automations-page-failing = Αποτυγχάνει
automations-page-at-work = { $count } σε εργασία
automations-page-turned-off = Απενεργοποιημένοι
automations-page-idle = Αδρανείς
automations-page-missing = Δεν είναι δυνατή η πρόσβαση σε: { $machines }. Λείπουν τα αποθετήρια που υπάρχουν μόνο εκεί.
automations-page-none = Κανένα αποθετήριο δεν έχει ακόμα αυτοματισμούς.
automations-page-none-hint = Προσθέστε έναν στη σελίδα «Αυτοματισμοί» ενός αποθετηρίου.
automations-page-runs-title = Εκτελέσεις του { $name }
automations-page-runs-reading = Ανάγνωση των εκτελέσεων…
automations-page-runs-kept = Διατηρούνται οι τελευταίες 50 εκτελέσεις.
automations-page-runs-log = Εμφάνιση αρχείου καταγραφής
automations-page-today = Σήμερα
automations-page-yesterday = Χθες
automations-page-runs-span = { $from } έως { $to }
automations-page-runs-empty =
    { $count ->
        [one] { $count } εκτέλεση, κανένα έτοιμο ζήτημα
       *[other] { $count } εκτελέσεις, κανένα έτοιμο ζήτημα
    }
automations-page-runs-started = Ξεκίνησαν: { $count }
automations-page-runs-left-out = { $count ->
        [one] Παραλείφθηκε { $count } ζήτημα
       *[other] Παραλείφθηκαν { $count } ζητήματα
    }
automations-page-runs-ended = { $outcome }: { $reason }
automations-page-source-file = { $names } · { $tracker } · από το `settings.toml`
automations-page-source-own = { $names } · { $tracker } · η δική σας λίστα
automations-page-stopped = Σταμάτησε: δείτε «Εκτελείται σε».
automations-page-cant-run-see = Δεν μπορεί να εκτελεστεί: ανοίξτε το για να δείτε γιατί
automations-page-signed-out-skipped = Το { $machine } δεν έχει συνδεθεί στο { $tracker }, οπότε τα ζητήματά του παραλείπονται.
automations-page-signed-out-skipped-command = Το { $machine } δεν έχει συνδεθεί στο { $tracker }, οπότε τα ζητήματά του παραλείπονται. Εκτελέστε αυτό στο { $machine }:
automations-page-cli-missing-skipped = Το { $cli } δεν είναι εγκατεστημένο στο { $machine }, οπότε τα ζητήματα του { $tracker } παραλείπονται.
automations-page-repositories-line = Ανοίξτε ένα για να αλλάξετε πού εκτελούνται οι αυτοματισμοί του.
automations-page-open-automations-of = Άνοιγμα αυτοματισμών του { $repository }
automations-page-show-all = Εμφάνιση όλου
automations-page-show-less = Σύμπτυξη
automations-page-started-of = Πριν από { $ago }: { $started ->
    [one] ξεκίνησε { $started }
   *[other] ξεκίνησαν { $started }
} από { $count }
automations-page-runs-started-of = Ξεκίνησαν: { $started } από { $count }
automations-page-shares-issues = Παίρνει τα ίδια ζητήματα με το { $repository }, που εκτελείται στο { $machine }.
automations-page-form-issues-from = Ζητήματα από: { $sources }
automations-page-form-no-source = Δεν έχουν συνδεθεί ακόμη ζητήματα.
