## Phase 11's words (ADR 0115): the commands' labels and what each `agent` failure code says, the lead's; Builder A's words for the toggles, the review bar, the Plan card and the queue's panel are in `modes`, Builder C's for chips, the linked row, the checkpoint picker and the restore dialog in `files`.

# What a phase 11 command is called in every menu. Case: toggle-plan-mode.
agent-label-toggle-plan-mode = Λειτουργία σχεδίου
# What a phase 11 command is called in every menu. Case: toggle-afk-mode.
# Same as English.
agent-label-toggle-afk-mode = AFK
# What a phase 11 command is called in every menu. Case: approve-plan.
agent-label-approve-plan = Έγκριση σχεδίου
# What a phase 11 command is called in every menu. Case: refine-plan.
agent-label-refine-plan = Βελτίωση σχεδίου
# What a phase 11 command is called in every menu. Case: hand-off-plan.
agent-label-hand-off-plan = Παράδοση σχεδίου…
# What a phase 11 command is called in every menu. Case: open-plan.
agent-label-open-plan = Άνοιγμα σχεδίου
# What a phase 11 command is called in every menu. Case: restore-checkpoint.
agent-label-restore-checkpoint = Επαναφορά σημείου ελέγχου…
# What a phase 11 command is called in every menu. Case: attach-folder.
agent-label-attach-folder = Επισύναψη φακέλου…
# What a phase 11 command is called in every menu. Case: link-directory.
agent-label-link-directory = Σύνδεση καταλόγου…
# What a phase 11 command is called in every menu. Case: show-compute-queue.
agent-label-show-compute-queue = Εμφάνιση ουράς υπολογισμών
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-review-pending.
agent-failure-plan-tool-disconnected = Η λειτουργία σχεδίου δεν είναι διαθέσιμη επειδή το Harness δεν έχει συνδεθεί με το εργαλείο σχεδίων του Ensemblr. Συνδέστε το ξανά και δοκιμάστε πάλι.
agent-failure-plan-review-pending = Ένα σχέδιο περιμένει την αξιολόγησή σας. Εγκρίνετέ το, βελτιώστε το ή παραδώστε το πρώτα.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: not-planning.
agent-failure-not-planning = Αυτή η συνομιλία δεν είναι σε Λειτουργία σχεδίου.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: no-pending-plan.
agent-failure-no-pending-plan = Κανένα σχέδιο δεν περιμένει αξιολόγηση.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-plan-too-long = Το σχέδιο είναι πολύ μεγάλο: έως { $limit } χαρακτήρες.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-write-failed.
agent-failure-plan-write-failed = Δεν ήταν δυνατή η αποθήκευση του σχεδίου. Διατηρείται η προηγούμενη έκδοση.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-not-found.
agent-failure-checkpoint-not-found = Το σημείο ελέγχου δεν υπάρχει πια: έχει διαγραφεί ή δεν δημιουργήθηκε ποτέ.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-turns-running = { $running ->
        [one] { $running } πράκτορας εργάζεται σε αυτόν τον χώρο εργασίας. Περιμένετε να τελειώσει ή διακόψτε τον.
       *[other] { $running } πράκτορες εργάζονται σε αυτόν τον χώρο εργασίας. Περιμένετε να τελειώσουν ή διακόψτε τους.
    }
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-failed.
agent-failure-checkpoint-failed = Δεν ήταν δυνατή η ανάγνωση ή η επαναφορά του σημείου ελέγχου.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-linked-directory-not-absolute = Δεν είναι δυνατή η σύνδεση του { $path }: δεν είναι πλήρης διαδρομή.
# A directory the user tried to link: nothing exists at the path.
agent-failure-linked-directory-missing = Δεν είναι δυνατή η σύνδεση του { $path }: δεν υπάρχει τίποτα εκεί.
# A directory the user tried to link: the path is a file.
agent-failure-linked-directory-not-directory = Δεν είναι δυνατή η σύνδεση του { $path }: δεν είναι φάκελος.
# A directory the user tried to link: the path is the filesystem root.
agent-failure-linked-directory-root = Δεν είναι δυνατή η σύνδεση του { $path }: είναι ολόκληρος ο δίσκος.
# A directory the user tried to link: it is inside the Workspace the agent already reads.
agent-failure-linked-directory-inside-workspace = Δεν είναι δυνατή η σύνδεση του { $path }: βρίσκεται μέσα σε αυτόν τον χώρο εργασίας, τον οποίο ο πράκτορας διαβάζει ήδη.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-too-many-linked-directories = Μια συνομιλία μπορεί να συνδέσει έως { $limit } καταλόγους.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: unknown-job.
agent-failure-unknown-job = Η διεργασία έχει ήδη φύγει από την ουρά.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-connector-locked = Το { $server } δεν μπορεί να οριστεί σε αυτή τη συνεδρία.
