## The Fleet's words: the Settings section, "Add to My Fleet", Remove and what a Fleet route says when it fails.

# Same as English.
fleet-section-title = Fleet

# The note under the Fleet section's title.
fleet-section-note = Τα μηχανήματα του Fleet σας φτάνουν στα περιβάλλοντα το ένα του άλλου χωρίς σύνδεση και μοιράζονται τους λογαριασμούς Linear, Kaneo και Infisical, τα secrets και τις συνδέσεις ζητημάτων κάθε αποθετηρίου. Κάθε μηχάνημα κρατά το δικό του κλειδί.

# Heading of the card describing this computer.
fleet-this-title = Αυτό το μηχάνημα

# Status when this Machine is in no Fleet.
fleet-not-joined = Δεν ανήκει σε Fleet

# Explains how to join a Fleet.
fleet-not-joined-body = Μπείτε από ένα περιβάλλον στο οποίο συνδέεστε μέσω SSH με το «Προσθήκη στο Fleet μου». Και τα δύο μηχανήματα παίρνουν ένα κλειδί και μαθαίνουν τις διευθύνσεις το ένα του άλλου.

# Status when this Machine is in a Fleet.
fleet-in-fleet = Στο Fleet

# Label before this Machine's key fingerprint.
fleet-fingerprint = Αποτύπωμα { $fingerprint }

# Heading of the listening choice.
fleet-listen-title = Ακρόαση

# Listening choice: every network interface.
fleet-listen-all = Κάθε διεπαφή

# Listening choice: only chosen addresses.
fleet-listen-chosen = Επιλεγμένες διευθύνσεις

# Listening choice: not listening.
fleet-listen-off = Ανενεργό

# Explains the "Every interface" choice.
fleet-listen-all-note = Οποιοδήποτε μηχάνημα του Fleet μπορεί να συνδεθεί, από οποιοδήποτε δίκτυο βρίσκεται αυτό το μηχάνημα.

# Explains the "Chosen addresses" choice.
fleet-listen-chosen-note = Μόνο αυτές οι διευθύνσεις δέχονται συνδέσεις Fleet.

# Explains the "Off" choice.
fleet-listen-off-note = Τίποτα δεν συνδέεται εδώ. Αυτό το μηχάνημα μπορεί ακόμη να φτάσει τα υπόλοιπα.

# Warning when "Chosen addresses" has no address ticked.
fleet-listen-none-chosen = Δεν υπάρχουν διευθύνσεις ακόμη. Επιλέξτε τουλάχιστον μία, αλλιώς τίποτα δεν ακούει.

# Label before the addresses this Machine listens on.
fleet-listening-on = Ακρόαση σε

# The disclosure that holds the port and the hostnames.
fleet-reach-title = Θύρα και ονόματα κεντρικών υπολογιστών

# Label of the port field.
fleet-port = Θύρα

# Error under the port field when the typed port is not a number from 1 to 65535.
fleet-port-problem = Μια θύρα είναι αριθμός από 1 έως 65535.

# The port field while it is empty: the Channel picks one.
fleet-port-placeholder = Προεπιλογή

# Heading of the hostnames list.
fleet-hostnames-title = Ονόματα κεντρικών υπολογιστών

# Explains what hostnames are for.
fleet-hostnames-note = Ονόματα που μπορούν να δοκιμάσουν τα άλλα μηχανήματα όταν αλλάζει μια διεύθυνση, όπως ένα όνομα από το DNS ή από ένα tailnet.

# Example hostname in the empty hostname field; keep it as a plausible example name.
# Same as English.
fleet-hostname-placeholder = mac-studio.tailnet.ts.net

# Button that adds a typed hostname; keep it short.
fleet-hostname-add = Προσθήκη

# Tooltip of the button that removes a hostname.
fleet-hostname-remove-tip = Αφαίρεση αυτού του ονόματος

# Shown when no hostname was added.
fleet-hostnames-none = Δεν έχουν προστεθεί ονόματα.

# Heading of the list of Machines in the Fleet.
fleet-members-title = Μέλη

# Shown when the Fleet has no other Machine.
fleet-members-none = Δεν υπάρχουν άλλα μηχανήματα ακόμη.

# Badge on the row that is this Machine; keep it short.
fleet-member-you = Αυτό το μηχάνημα

# A member's status: it answers.
fleet-member-reachable = Προσβάσιμο

# A member's status: it doesn't answer.
fleet-member-unreachable = Μη προσβάσιμο

# A member's status while it is being checked.
fleet-member-checking = Έλεγχος

# Label before the name of the Machine that added a member.
fleet-added-by = Προστέθηκε από { $name }

# A member's ⋯ button: its tooltip.
fleet-more = Περισσότερες ενέργειες

# Button that adds an Environment's computer to My Fleet.
fleet-add-to-fleet = Προσθήκη στο Fleet μου

# Note shown on a Mac before the first add.
fleet-add-mac-note = Την πρώτη φορά, το macOS ρωτά αν θα επιτρέψει εισερχόμενες συνδέσεις. Επιτρέψτε τες, αλλιώς τα άλλα μηχανήματα δεν θα φτάνουν αυτό.

# Button label while adding; keep it short.
fleet-adding = Προσθήκη

# Tooltip of "Add to My Fleet".
fleet-add-tip = Και τα δύο μηχανήματα μπαίνουν στο Fleet και το καθένα μαθαίνει πώς να φτάσει το άλλο.

# Headline when adding failed; a reason may follow.
fleet-add-failed = Δεν ήταν δυνατή η προσθήκη στο Fleet.

# Toast after a Machine was removed.
fleet-removed-from-fleet = Αφαιρέθηκε από το Fleet

# A member's status, and the reason a route fails, when the Fleet no longer admits it.
fleet-not-admitted = Δεν ανήκει πια σε αυτό το Fleet

# Toast when removing failed.
fleet-remove-failed = Δεν ήταν δυνατή η αφαίρεση από το Fleet. Δοκιμάστε ξανά.

# Toast when saving a Fleet setting failed.
fleet-save-failed = Δεν ήταν δυνατή η αποθήκευση. Δοκιμάστε ξανά.

# Confirm button of the Remove dialog.
fleet-remove-ok = Αφαίρεση από το Fleet

# Menu item that adds to My Fleet.
fleet-menu-add = Προσθήκη στο Fleet μου

# Menu item that opens the Remove dialog.
fleet-menu-remove = Αφαίρεση από το Fleet…

# Menu item that opens the Fleet section of Settings.
# Same as English.
fleet-menu-settings = Fleet…

# Route line of an entry reached through the Fleet.
fleet-route-fleet = Μέσω του Fleet σας

# Route line of an entry with both routes. { $ssh } is the SSH route's text.
fleet-route-fleet-or-ssh = Μέσω του Fleet σας ή { $ssh }

# Remove dialog title. { $name } is the Machine's name.
fleet-remove-title = Αφαίρεση του { $name } από το Fleet;

# Remove dialog body. { $name } is the Machine's name.
fleet-remove-body = Το { $name } δεν θα μπορεί να φτάσει κανένα περιβάλλον εδώ μέχρι να ξαναμπεί.

# Remove dialog, after the body, when the Machine holds something shared. "It" is the Machine.
fleet-remove-forgets = Ξεχνά όσα μοιράζεται το Fleet σας μόλις το μάθει.

# Remove dialog, last, when the Machine added others. { $added } is a comma-separated list of names.
fleet-remove-added = Είχε προσθέσει: { $added }. Αυτά μένουν και το Fleet τα συνυπολογίζει ακόμη.

# Why "Add to My Fleet" failed; this computer has no keyring that can keep the key. { $machine } is the Machine's name.
fleet-add-no-keyring-here = Το { $machine } δεν έχει θησαυροφυλάκιο κλειδιών που να μπορεί να κρατήσει το κλειδί του Fleet. Ανοίξτε Ρυθμίσεις, Ενσωματώσεις και επιλέξτε { $choice }, και προσθέστε το ξανά.

# Why "Add to My Fleet" failed on another computer. { $machine } is its name; keep the command as is.
fleet-add-no-keyring-there = Το { $machine } δεν έχει θησαυροφυλάκιο κλειδιών που να μπορεί να κρατήσει το κλειδί του Fleet. Στο { $machine }, εκτελέστε `ensemblr secrets use-file-store` και προσθέστε το ξανά.

# The headline of a failed add, then the reason. { $reason } is a sentence.
fleet-add-failed-reason = Δεν ήταν δυνατή η προσθήκη στο Fleet. { $reason }

# A Fleet route failed: this Machine is in no Fleet.
fleet-tunnel-not-joined = Αυτό το μηχάνημα δεν ανήκει ακόμη σε Fleet.

# A Fleet route failed: no address answered. { $name } is the Machine, { $tried } the addresses tried.
fleet-tunnel-unreachable = Δεν απάντησε τίποτα για το { $name } στο { $tried }.

# A Fleet route failed: the other side runs another Fleet version. { $name } is the Machine, { $theirs } and { $ours } version numbers.
fleet-tunnel-version-theirs = Το { $name } χρειάζεται ενημέρωση: μιλά την έκδοση { $theirs } του Fleet, ενώ αυτή η πλευρά την { $ours }.

# Same, when this Machine is the older one.
fleet-tunnel-version-ours = αυτό το μηχάνημα χρειάζεται ενημέρωση: μιλά την έκδοση { $ours } του Fleet, ενώ η άλλη πλευρά την { $theirs }.

# A Fleet route failed: the other Machine took too long. { $name } is the Machine.
fleet-tunnel-timeout = Το { $name } άργησε πολύ να απαντήσει.

# Remove dialog, the heading of what to do if the Machine is lost. { $name } is the Machine's name.
fleet-remove-lost = Αν χαθεί το { $name }

# Under that heading. "It" is the Machine; the steps are the rows below.
fleet-remove-lost-line = Κρατά τα αντίγραφά του. Αυτά τα βήματα τα αχρηστεύουν.

# The step for every Linear account, beside their names.
fleet-remove-lost-linear = Αποσυνδέστε και συνδέστε ξανά.

# The step for every Kaneo account.
fleet-remove-lost-kaneo = Αλλάξτε το κλειδί API ή τερματίστε τη συνεδρία στο Kaneo.

# The step for every Infisical Machine Identity.
fleet-remove-lost-infisical = Αντικαταστήστε τα client secrets στο Infisical.

# The shared Secret rows, counted: a row's name, its step under it.
fleet-remove-lost-rows = { $count ->
        [one] { $count } κοινόχρηστο secret
       *[other] { $count } κοινόχρηστα secrets
    }

# The step for the { $count } shared Secret rows.
fleet-remove-lost-rows-step = { $count ->
        [one] Αντικαταστήστε την τιμή του στην πηγή της.
       *[other] Αντικαταστήστε τις τιμές τους στην πηγή τους.
    }

fleet-shared-notice = Το Fleet σας μοιράζεται πλέον λογαριασμούς Linear, Kaneo και Infisical, secrets και τις συνδέσεις ζητημάτων κάθε αποθετηρίου. Όσα secrets διέφεραν μεταξύ μηχανημάτων μένουν στο καθένα με την ένδειξη «Μόνο σε αυτό το μηχάνημα».
