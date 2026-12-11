## Copying settings and sign-ins between Environments, and Open in over SSH.

# Title of the "Copy settings to…" dialog.
copy-settings-title = Αντιγραφή ρυθμίσεων
# What copying settings does. $from is the computer the settings come from.
copy-settings-body = Οι ρυθμίσεις σας στο { $from } γράφονται στον υπολογιστή που θα επιλέξετε. Οι ρυθμίσεις εκείνου του υπολογιστή που δεν έχετε ορίσει εδώ μένουν όπως είναι.
# The destination picker's label.
copy-copy-to = Αντιγραφή σε
# Shown while the plan of what to copy loads.
copy-planning = Καταμέτρηση ρυθμίσεων…
# What would be written. $count is the number of settings, $to the destination computer.
copy-will-write = { $count ->
    [0] Δεν υπάρχει τίποτα για αντιγραφή: δεν έχετε ορίσει κάτι που να μεταφέρεται στο { $to }.
    [one] { $count } ρύθμιση θα γραφτεί στο { $to }.
   *[other] { $count } ρυθμίσεις θα γραφτούν στο { $to }.
}
# What stays behind. $shown is a comma-separated list of up to five setting keys, $more how many further keys are not listed.
copy-left-out = Εξαιρούνται επειδή ανήκουν σε έναν υπολογιστή: { $shown }{ $more ->
    [0] {""}
   *[other] {" "}και ακόμη { $more }
}.
# The dialog's confirm button once the count is known.
copy-settings-ok = { $count ->
    [one] Αντιγραφή { $count } ρύθμισης
   *[other] Αντιγραφή { $count } ρυθμίσεων
}
# The dialog's confirm button before the count is known.
copy-settings-ok-plain = Αντιγραφή ρυθμίσεων
# The confirm button while the copy runs.
copy-copying = Αντιγραφή…
# The toast after settings were copied. $count is the number of settings, $to the destination computer.
copy-settings-copied = { $count ->
    [one] Αντιγράφηκε { $count } ρύθμιση στο { $to }.
   *[other] Αντιγράφηκαν { $count } ρυθμίσεις στο { $to }.
}
# The cancel button.
copy-cancel = Άκυρο
# Shown when the plan of settings to copy couldn't be read.
copy-plan-failed = Δεν ήταν δυνατή η ανάγνωση των ρυθμίσεων προς αντιγραφή.

# Title of the "Copy sign-in to…" dialog.
copy-sign-in-title = Αντιγραφή σύνδεσης
# What copying a sign-in does. $from is the computer the sign-in comes from.
copy-sign-in-body = Επιλέξτε μια σύνδεση στο { $from } και τον υπολογιστή στον οποίο θα δοθεί.
# The sign-in picker's label.
copy-what = Σύνδεση
# Note under the GitHub row.
copy-github-note = Αντιγράφει το token που εκτυπώνει το gh για το github.com, το οποίο μπορεί να είναι ένα GH_TOKEN ορισμένο εκεί για το Ensemblr. Δεν αποθηκεύεται ποτέ σε αυτόν τον υπολογιστή.
# Note under the GitLab row.
copy-gitlab-note = Αντιγράφει το token που χρησιμοποιεί το glab για τον παρακάτω διακομιστή, το οποίο μπορεί να είναι ένα GITLAB_TOKEN ορισμένο εκεί για το Ensemblr. Δεν αποθηκεύεται ποτέ σε αυτόν τον υπολογιστή.
# Second note under the GitLab row: browser sign-ins give the other computer no refresh token.
copy-gitlab-oauth-note = Αν το glab συνδέθηκε μέσω του προγράμματος περιήγησης, αυτό το token λήγει μέσα σε λίγες ώρες στον άλλο υπολογιστή, ο οποίος δεν λαμβάνει refresh token. Συνδεθείτε εκεί με glab auth login για να το κρατήσετε.
# Third note under the GitLab row: a variable on the other computer wins over the copied token.
copy-gitlab-environment-note = Ένα GITLAB_TOKEN στο περιβάλλον του άλλου υπολογιστή υπερισχύει του αντιγραμμένου token.
# The GitLab host field's label. The field starts as gitlab.com.
copy-gitlab-host = Διακομιστής GitLab
# Shown under the GitLab host field when it holds no host.
copy-gitlab-host-missing = Εισαγάγετε έναν διακομιστή GitLab, όπως το gitlab.com.
# The GitLab sign-in's name in the toast. $host is the host.
# Same as English.
copy-gitlab-named = GitLab ({ $host })
# Note under the Linear row.
copy-linear-note = Το Linear συνδέει κάθε υπολογιστή ξεχωριστά: ο browser σας ανοίγει εδώ και ο άλλος υπολογιστής παίρνει τη δική του πρόσβαση. Τα tokens δεν αντιγράφονται ποτέ.
# An Infisical row. $label names the Infisical sign-in.
# Same as English.
copy-infisical = Infisical: { $label }
# Note under an Infisical row.
copy-infisical-note = Αντιγράφει το client id και το secret της Machine Identity. Το secret περνά μία φορά από αυτή την εφαρμογή και δεν αποθηκεύεται ποτέ εδώ.
# Warning shown when the destination keeps secrets in a file. $to is the destination computer.
copy-file-store = Το { $to } κρατά τα μυστικά σε αρχείο και όχι σε θησαυροφυλάκιο κλειδιών, επειδή δεν έχει. Όποιος μπορεί να διαβάσει τα αρχεία αυτού του χρήστη μπορεί να διαβάσει αυτή τη σύνδεση.
# The sign-in dialog's confirm button.
copy-sign-in-ok = Αντιγραφή σύνδεσης
# The toast after a sign-in was copied. $what names the sign-in, $to the destination computer.
copy-sign-in-copied = Η σύνδεση { $what } αντιγράφηκε στο { $to }.
# The toast after Linear's own sign-in finished on the other computer. $to is that computer.
copy-linear-connected = Το Linear συνδέθηκε στο { $to }.
# Shown while the user finishes signing in in their browser.
copy-waiting-browser = Αναμονή να ολοκληρώσετε τη σύνδεση στον browser σας…
# Shown when there is no sign-in to copy.
copy-no-sign-ins = Δεν υπάρχει τίποτα για αντιγραφή.

# The Open in menu's note for a Workspace on another computer.
copy-remote-note = Ανοίγει μέσω SSH με τη δική σας ρύθμιση SSH.
