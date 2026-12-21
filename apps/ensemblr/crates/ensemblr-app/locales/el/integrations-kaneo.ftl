# Same as English.
integrations-kaneo-name = Kaneo
integrations-kaneo-accounts = Λογαριασμοί Kaneo
integrations-kaneo-description = Κάθε λογαριασμός έχει πρόσβαση σε κάθε οργανισμό Kaneo και έργο Kaneo σας.
integrations-kaneo-connect = Σύνδεση Kaneo
integrations-kaneo-connect-key = Σύνδεση με κλειδί API
integrations-kaneo-browser = Σύνδεση μέσω προγράμματος περιήγησης
integrations-kaneo-address = Διεύθυνση Kaneo
integrations-kaneo-address-help = Η διεύθυνση όπου ανοίγετε το Kaneo. Χρησιμοποιήστε HTTPS, εκτός από localhost και loopback.
integrations-kaneo-api-address = Διεύθυνση API (προαιρετική)
integrations-kaneo-key = Κλειδί API
integrations-kaneo-key-help = Δημιουργήστε κλειδί στο Kaneo: Settings → Account → API Keys.
integrations-kaneo-key-required = Εισαγάγετε κλειδί API ή συνδεθείτε μέσω προγράμματος περιήγησης.
integrations-kaneo-connected = Συνδεδεμένο
integrations-kaneo-reconnect = Επανασύνδεση
integrations-kaneo-reconnect-required = Απαιτείται επανασύνδεση
integrations-kaneo-unreachable = Μη προσβάσιμο
integrations-kaneo-spec-refused = Η προδιαγραφή απορρίφθηκε
integrations-kaneo-disconnect = Αποσύνδεση
integrations-kaneo-disconnect-body = Αποσύνδεση του λογαριασμού Kaneo και διαγραφή των αποθηκευμένων ζητημάτων του;
integrations-kaneo-address-invalid = Εισαγάγετε έγκυρη διεύθυνση HTTPS, ή HTTP μόνο σε localhost ή loopback.
integrations-kaneo-spec-notice = Από αυτή την εγκατάσταση Kaneo λείπει { $missing }. Υποστηρίζεται από { $floor }.
integrations-kaneo-unauthorized = Το Kaneo απέρριψε το διαπιστευτήριο. Συνδέστε ξανά τον λογαριασμό.
integrations-kaneo-rate-limited = Το Kaneo περιορίζει τα αιτήματα. Δοκιμάστε αργότερα.
integrations-kaneo-sign-in-timed-out = Η σύνδεση Kaneo έληξε. Δοκιμάστε ξανά.
integrations-kaneo-sign-in-denied = Η σύνδεση Kaneo απορρίφθηκε. Δοκιμάστε ξανά.
integrations-kaneo-sign-in-canceled = Η σύνδεση Kaneo ακυρώθηκε.
integrations-kaneo-ports-busy = Οι θύρες επιστροφής είναι κατειλημμένες. Κλείστε μια άλλη σύνδεση και δοκιμάστε ξανά.
integrations-kaneo-asset-host-refused = Το Kaneo απέρριψε τη διεύθυνση του συνημμένου.
integrations-kaneo-narrowed = Δεν ήταν δυνατή η ανάγνωση ορισμένων λογαριασμών Kaneo. Εμφανίζονται αποθηκευμένα ζητήματα.
integrations-kaneo-close-out-skipped = Δεν ήταν δυνατό το κλείσιμο του συνδεδεμένου ζητήματος Kaneo.
integrations-kaneo-project-key-ambiguous = Το κλειδί αντιστοιχεί σε πολλά έργα Kaneo. Ορίστε αναγνωριστικό έργου Kaneo.
integrations-kaneo-sync-paused = Ο συγχρονισμός Kaneo σταμάτησε λόγω ορίου αιτημάτων. Συνεχίζεται στην επόμενη ανανέωση.
# Same as English.
integrations-kaneo-account-line = Συνδεδεμένος ως { $user } · { $state }{ $has-refusal ->
        [yes] { " " }· { $refusal }
       *[no] { "" }
    }{ $has-expiry ->
        [yes] { " " }· { $expiry }
       *[no] { "" }
    }
integrations-kaneo-expires = Λήξη συνεδρίας: { $expiry }
integrations-kaneo-copy = Αντιγραφή
integrations-kaneo-copy-note = Το διαπιστευτήριο Kaneo αντιγράφεται μία φορά στην αποθήκη μυστικών του επιλεγμένου περιβάλλοντος.

# Same as English.
integrations-kaneo-account-name = { $name } · { $detail }
integrations-kaneo-account-name-both = { $name } · { $authority } · { $person }
# Same as English.
integrations-kaneo-copy-name = Kaneo: { $account }
integrations-kaneo-copy-needs-target = Προσθέστε άλλο περιβάλλον για αντιγραφή αυτού του λογαριασμού.

integrations-kaneo-date = { $day }/{ $month }/{ $year }
