## What both apps say when a turn or an agent failed (ADR 0211, 0328).

ui-failure-rate-limit = { $agent }: συμπληρώθηκε το όριο συχνότητας αιτημάτων της συνδρομής.
ui-failure-billing = { $agent }: ο λογαριασμός του παρόχου δεν μπορεί να πληρώσει αυτόν τον γύρο.
ui-failure-refusal = { $agent }: το μοντέλο αρνήθηκε να απαντήσει.
ui-failure-crash-status = { $agent }: σταμάτησε, η διεργασία του τερμάτισε με κατάσταση { $status }.
ui-failure-crash-killed = { $agent }: σταμάτησε, η διεργασία του τερματίστηκε βίαια.
ui-failure-disconnected = { $agent }: έχασε τη σύνδεσή του με τον πάροχο.
ui-failure-not-signed-in = { $agent }: δεν είναι συνδεδεμένο ή η σύνδεσή του έληξε.
ui-failure-other = { $agent }: σταμάτησε με σφάλμα.
ui-failure-account-blocked = { $agent }: ο πάροχος απέκλεισε αυτόν τον λογαριασμό.
ui-failure-provider-unavailable = { $agent }: ο πάροχος δεν είναι διαθέσιμος.
ui-failure-invalid-request = { $agent }: ο πάροχος απέρριψε το αίτημα.
ui-failure-model-unavailable = { $agent }: το μοντέλο δεν είναι διαθέσιμο σε αυτόν τον λογαριασμό.
ui-failure-context-full = { $agent }: η συνομιλία δεν χωρά πια στο παράθυρο περιβάλλοντος.
ui-failure-limit-output = { $agent }: το μοντέλο έφτασε το όριο εξόδου για αυτόν τον γύρο.
ui-failure-limit-turns = { $agent }: έφτασε το όριο γύρων.
ui-failure-limit-spend = { $agent }: έφτασε το όριο δαπάνης για αυτόν τον γύρο.
ui-failure-limit-attempts = { $agent }: εξαντλήθηκαν οι προσπάθειες.
ui-failure-cancelled-harness = { $agent }: ακύρωσε τον γύρο.
ui-failure-cancelled-hook = { $agent }: διακόπηκε από ένα hook.

ui-failure-agent-next-sign-in = Συνδεθείτε και ζητήστε ξανά αυτή την εργασία.
ui-failure-agent-next-pi = Εκτελέστε το pi σε τερματικό, πληκτρολογήστε /login και ζητήστε ξανά αυτή την εργασία.
ui-failure-agent-next-plan = Ελέγξτε τη συνδρομή και τη χρέωση και ζητήστε ξανά αυτή την εργασία.
ui-failure-agent-next-wait = Περιμένετε λίγο και ζητήστε ξανά αυτή την εργασία.
ui-failure-agent-next-model = Ζητήστε ξανά αυτή την εργασία με άλλο μοντέλο.
ui-failure-agent-next-again = Μπορείτε να ζητήσετε ξανά αυτή την εργασία.

ui-failure-sign-in = Σύνδεση
ui-failure-switch-model = Αλλαγή μοντέλου
ui-failure-open-status-page = Άνοιγμα σελίδας κατάστασης
ui-failure-open-diagnostics = Άνοιγμα διαγνωστικών

ui-failure-details = Λεπτομέρειες
# Same as English.
ui-failure-http-status = HTTP { $status }
