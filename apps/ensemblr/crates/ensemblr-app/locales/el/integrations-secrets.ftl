## The keyring's, Machine Identities' and Secret rows' words.

# The Secrets pane's line while the computer that holds its Project isn't connected, so nothing it asks can be read or saved.
integrations-secrets-not-connected = Ο υπολογιστής που κρατά αυτό το έργο δεν είναι συνδεδεμένος, οπότε τα μυστικά του δεν μπορούν να διαβαστούν ή να αποθηκευτούν.
# Why one Machine Identity's projects are missing from a merged picker. Case: auth-failed.
integrations-secrets-narrowed-auth-failed = Δεν ήταν δυνατή η εμφάνιση των έργων Infisical για το { $label }: τα διαπιστευτήρια του πελάτη απορρίφθηκαν.
# Why one Machine Identity's projects are missing from a merged picker. Case: unreachable.
integrations-secrets-narrowed-unreachable = Δεν ήταν δυνατή η εμφάνιση των έργων Infisical για το { $label }: η εγκατάστασή του δεν ήταν προσβάσιμη.
# Why one Machine Identity's projects are missing from a merged picker. Case: keyring-unavailable.
integrations-secrets-narrowed-keyring-unavailable = Δεν ήταν δυνατή η εμφάνιση των έργων Infisical για το { $label }: το θησαυροφυλάκιο κλειδιών δεν έδωσε το Client Secret.
# Why one Machine Identity's projects are missing from a merged picker. Case: secret-missing.
integrations-secrets-narrowed-secret-missing = Δεν ήταν δυνατή η εμφάνιση των έργων Infisical για το { $label }: το Client Secret λείπει από το θησαυροφυλάκιο κλειδιών.
# What `failure` says. Case: keyring-unavailable.
integrations-secrets-failure-keyring-unavailable = Δεν υπάρχει διαθέσιμο θησαυροφυλάκιο κλειδιών. Επιλέξτε την κρυπτογραφημένη αποθήκη αρχείου πριν αποθηκεύσετε μυστικό.
# What `failure` says. Case: infisical-insecure-url.
integrations-secrets-failure-infisical-insecure-url = Χρησιμοποιήστε HTTPS για το Infisical, εκτός από εγκατάσταση σε αυτόν τον υπολογιστή.
# What `failure` says. Case: infisical-auth-failed.
integrations-secrets-failure-infisical-auth-failed = Το Infisical απέρριψε το Client ID και το Client Secret.
# What `failure` says. Case: infisical-unreachable.
integrations-secrets-failure-infisical-unreachable = Το Infisical δεν ήταν προσβάσιμο.
# What `failure` says. Case: unknown-infisical-account.
integrations-secrets-failure-unknown-infisical-account = Αυτή η Machine Identity δεν υπάρχει πλέον σε αυτόν τον υπολογιστή.
# What `failure` says. Case: infisical-no-account.
integrations-secrets-failure-infisical-no-account = Καμία Machine Identity δεν έχει πρόσβαση στη συνδεδεμένη εγκατάσταση Infisical.
# What `failure` says. Case: infisical-ambiguous-account.
integrations-secrets-failure-infisical-ambiguous-account = Επιλέξτε ποια Machine Identity θα χρησιμοποιείται για αυτόν τον σύνδεσμο μυστικών.
# What `failure` says. Case: invalid-env-name.
integrations-secrets-failure-invalid-env-name = Χρησιμοποιήστε όνομα μεταβλητής περιβάλλοντος όπως API_KEY. Τα ονόματα ENSEMBLR_ είναι δεσμευμένα.
# What `notice` says. Case: infisical-fallback-used.
integrations-secrets-notice-infisical-fallback-used = Το Infisical δεν απάντησε, οπότε αυτή η εκκίνηση χρησιμοποίησε τις τελευταίες τιμές που επέστρεψε.
# What `notice` says. Case: infisical-unavailable.
integrations-secrets-notice-infisical-unavailable = Το Infisical δεν απάντησε. Η διεργασία ξεκίνησε χωρίς τις μεταβλητές του.
# What `notice` says. Case: infisical-no-account-for-link.
integrations-secrets-notice-infisical-no-account-for-link = Αυτός ο σύνδεσμος μυστικών δεν έχει αντίστοιχη Machine Identity σε αυτόν τον υπολογιστή.
# What `notice` says. Case: weak-secret-store-in-use.
integrations-secrets-notice-weak-secret-store-in-use = Τα μυστικά βρίσκονται σε κρυπτογραφημένο αρχείο με το κλειδί του δίπλα του. Αυτό είναι πιο αδύναμο από το θησαυροφυλάκιο κλειδιών του συστήματος.
# A Secrets notice's fix, where a Workspace shows it.
integrations-secrets-open-secrets = Άνοιγμα ρυθμίσεων μυστικών
# The tooltip of a Workspace's Secrets notice's ×.
integrations-secrets-hide-notice = Απόκρυψη σε αυτόν τον χώρο εργασίας έως την επανεκκίνηση του Ensemblr
# The Project's link that no Machine Identity here can read.
integrations-secrets-no-identity = Καμία Machine Identity σε αυτόν τον υπολογιστή δεν μπορεί να διαβάσει αυτόν τον σύνδεσμο, οπότε οι εκκινήσεις δεν λαμβάνουν κανένα από τα μυστικά του.
# Keyring.
integrations-secrets-keyring = Αποθήκευση μυστικών
# Keyring line.
integrations-secrets-keyring-line = Πού φυλάει αυτός ο υπολογιστής τα διαπιστευτήρια και τα secrets.
# The same inside a Fleet: it stands above the three account lists.
integrations-secrets-keyring-line-fleet = Πού φυλάει αυτός ο υπολογιστής τα διαπιστευτήρια και τα secrets. Οι λογαριασμοί Linear, Kaneo και Infisical μοιράζονται με κάθε μηχάνημα του Fleet σας.
# The store's row in its card: where they are kept now.
integrations-secrets-stored-in = Αποθηκεύονται σε
# System keyring.
integrations-secrets-system-keyring = Θησαυροφυλάκιο κλειδιών συστήματος
# Weak file.
integrations-secrets-weak-file = Κρυπτογραφημένο αρχείο (πιο αδύναμο)
# Memory.
integrations-secrets-memory = Μόνο μνήμη
# Unavailable.
integrations-secrets-unavailable = Μη διαθέσιμο
# Accept weak.
integrations-secrets-accept-weak = Χρήση κρυπτογραφημένου αρχείου
# Confirm weak.
integrations-secrets-confirm-weak = Χρήση κρυπτογραφημένου αρχείου
# Weak question.
integrations-secrets-weak-question = Να κρατηθούν τα μυστικά σε κρυπτογραφημένο αρχείο;
# Weak warning.
integrations-secrets-weak-warning = Το αρχείο είναι κρυπτογραφημένο, αλλά το κλειδί του αποθηκεύεται δίπλα του. Όποιος μπορεί να διαβάσει και τα δύο αρχεία μπορεί να ανακτήσει τα μυστικά.
# Identities.
# Same as English.
integrations-secrets-identities = Infisical
# Identities line.
integrations-secrets-identities-line = Κάθε ταυτότητα διαβάζει μόνο τα έργα Infisical στα οποία έχει πρόσβαση.
# Add identity.
integrations-secrets-add-identity = Προσθήκη Machine Identity
# Recheck.
integrations-secrets-recheck = Νέος έλεγχος
# Remove.
integrations-secrets-remove = Αφαίρεση
# Remove line.
integrations-secrets-remove-line = Τα έργα που συνδέονται μέσω αυτής δεν θα λαμβάνουν τα μυστικά τους μέχρι να την προσθέσετε ξανά.
# The question before removing a Machine Identity.
integrations-secrets-remove-question = Αφαίρεση του { $label };
# Connected.
integrations-secrets-connected = Συνδεδεμένο
# Auth failed.
integrations-secrets-auth-failed = Τα διαπιστευτήρια πελάτη απορρίφθηκαν
# Unreachable.
integrations-secrets-unreachable = Η εγκατάσταση δεν είναι προσβάσιμη
# Keyring unavailable.
integrations-secrets-keyring-unavailable = Το θησαυροφυλάκιο κλειδιών δεν είναι διαθέσιμο, οπότε το Client Secret δεν διαβάστηκε
# Secret missing.
integrations-secrets-secret-missing = Λείπει το Client Secret: προσθέστε ξανά τη Machine Identity
# Label.
integrations-secrets-label = Όνομα
# Site.
integrations-secrets-site = Εγκατάσταση
# The hint under the instance field. $us and $eu are the two cloud addresses.
integrations-secrets-site-hint = ΗΠΑ: { $us } · ΕΕ: { $eu }
# Client id.
# Same as English.
integrations-secrets-client-id = Client ID
# Client secret.
integrations-secrets-client-secret = Client Secret
# The fields' placeholders: an example where a label would only repeat.
integrations-secrets-label-placeholder = Για παράδειγμα production
# Client id placeholder.
integrations-secrets-client-id-placeholder = Από το Universal Auth της ταυτότητας
# Add.
integrations-secrets-add = Προσθήκη
# Cancel.
integrations-secrets-cancel = Άκυρο
# Repo link.
integrations-secrets-repo-link = Σύνδεσμος μυστικών
# Repo link line.
integrations-secrets-repo-link-line = Ένας σύνδεσμος ορίζει έργο, περιβάλλον και διαδρομή Infisical. Οι τιμές επιλύονται μόνο όταν ξεκινά ένα τερματικό ή σενάριο.
# Secret rows.
integrations-secrets-secret-rows = Γραμμές μυστικών
# Secret rows line.
integrations-secrets-secret-rows-line = Οι τιμές είναι μόνο για εγγραφή. Το Ensemblr δείχνει ονόματα και πεδία αντικατάστασης, ποτέ αποθηκευμένες τιμές.
# Value.
integrations-secrets-value = Νέα τιμή
# Delete.
integrations-secrets-delete = Διαγραφή
# Delete line.
integrations-secrets-delete-line = Η τιμή του φεύγει από αυτόν τον υπολογιστή και δεν μπορεί να ανακτηθεί.
# The question before deleting a secret.
integrations-secrets-delete-question = Διαγραφή του { $name };
# No link.
integrations-secrets-no-link = Δεν έχει οριστεί σύνδεσμος Infisical για αυτό το αποθετήριο.
# Loading.
integrations-secrets-loading = Ανάγνωση μυστικών…
# App scope.
integrations-secrets-app-scope = Εφαρμογή
# Repository scope.
integrations-secrets-repository-scope = Αποθετήριο
# Workspace scope.
integrations-secrets-workspace-scope = Χώρος εργασίας
# Link project.
integrations-secrets-link-project = Έργο
# Link environment.
integrations-secrets-link-environment = Περιβάλλον
# Link path.
integrations-secrets-link-path = Διαδρομή
integrations-secrets-link-path-line = Η / διαβάζει τον ριζικό φάκελο του περιβάλλοντος.
# Save link.
integrations-secrets-save-link = Αποθήκευση συνδέσμου
# Save detected line.
integrations-secrets-save-detected-line = Η αποθήκευση γράφει αυτή την επιλογή στο .ensemblr/settings.toml.
# Detected.
integrations-secrets-detected = Εντοπίστηκε από το .infisical.json
# Committed.
integrations-secrets-committed = Αποθηκευμένο στο .ensemblr/settings.toml
# Dismiss.
integrations-secrets-dismiss = Παράβλεψη
# Choose identity.
integrations-secrets-choose-identity = Επιλογή ταυτότητας
# Workspace.
integrations-secrets-workspace = Εγγραφή μέσω χώρου εργασίας
# Site needs https.
integrations-secrets-site-needs-https = Η διεύθυνση ξεκινά με https://.
# Needs client id.
integrations-secrets-needs-client-id = Εισαγάγετε το Client ID της ταυτότητας.
# Needs secret.
integrations-secrets-needs-secret = Εισαγάγετε το Client Secret της ταυτότητας.
# More than one Machine Identity matches the instance.
integrations-secrets-ambiguous-identity = Περισσότερες από μία ταυτότητες ταιριάζουν με αυτή την εγκατάσταση.
# The heading over the names a Secret resolves to.
integrations-secrets-resolved-names = Επιλυμένα ονόματα
# A stored Secret's line.
integrations-secrets-stored-here = Αποθηκευμένο σε αυτόν τον υπολογιστή. Η τιμή μένει κρυφή.
# Under the new Secret's name.
integrations-secrets-name-replaces = Αν χρησιμοποιήσετε υπάρχον όνομα, η τιμή του αντικαθίσταται.
# Secrets with no Project chosen.
integrations-secrets-choose-project = Επιλέξτε ένα έργο για να επεξεργαστείτε τα μυστικά του.
# A link whose Machine Identity is gone.
integrations-secrets-unknown-identity = Άγνωστη ταυτότητα
# What a computer-wide Secret reaches.
integrations-secrets-scope-everywhere = Κάθε έργο και χώρο εργασίας σε αυτόν τον υπολογιστή.
# What a Project's Secret reaches.
integrations-secrets-scope-project = Κάθε χώρο εργασίας σε αυτό το έργο.
# What a Workspace's Secret reaches.
integrations-secrets-scope-workspace = Μόνο τον επιλεγμένο χώρο εργασίας.
# The empty list of machine identities.
integrations-secrets-no-identities = Δεν υπάρχουν ακόμη Machine Identities
# The add row's name once an identity is listed.
integrations-secrets-another-identity = Άλλη Machine Identity
# The add dialog's line: what a machine identity is for.
integrations-secrets-add-identity-line = Μια Machine Identity επιτρέπει στο Ensemblr να διαβάζει τα μυστικά των έργων σας από το Infisical σε αυτόν τον υπολογιστή, όταν ξεκινά ένα τερματικό ή σενάριο.
# Under the client secret field.
integrations-secrets-secret-once = Στέλνεται μία φορά και δεν εμφανίζεται ξανά.

integrations-secrets-remove-line-fleet = Αφαιρείται από κάθε μηχάνημα του Fleet σας. Τα έργα που συνδέονται μέσω αυτής δεν λαμβάνουν τα secrets τους μέχρι να την προσθέσετε ξανά.

integrations-secrets-delete-line-fleet = Η τιμή του φεύγει από κάθε μηχάνημα του Fleet σας και δεν μπορεί να ανακτηθεί.

integrations-secrets-stored-shared = Κοινόχρηστο με το Fleet σας. Η τιμή μένει κρυφή.

integrations-secrets-stored-only-here = Μόνο σε αυτό το μηχάνημα. Η τιμή μένει κρυφή.

integrations-secrets-only-here = Μόνο σε αυτό το μηχάνημα

integrations-secrets-share-question = Κοινή χρήση του { $name } με το Fleet σας;

integrations-secrets-share-line = Το Fleet σας έχει ήδη γραμμή με αυτό το όνομα. Αυτή η τιμή την αντικαθιστά σε κάθε μηχάνημα.

integrations-secrets-share-ok = Κοινή χρήση
