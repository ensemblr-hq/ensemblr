## Agent control: failure notices and the confirmation card an agent's request opens.

# A confirmation answered or withdrawn before the user's answer arrived.
control-failure-unknown-confirmation = Αυτό το αίτημα έχει ήδη απαντηθεί ή ανακληθεί.

# Who asks, as a sentence's subject: an agent whose tab the app doesn't know yet.
control-asker-unknown-tab = Ένας πράκτορας
# Who asks, as a sentence's subject: an agent running in a Workspace terminal.
control-asker-terminal = Ένας πράκτορας σε τερματικό

# The card's title. $who is the asker, $action what it wants to do ("merge the pull request").
control-title-write = { $who } θέλει να { $action }
# The card's title for a peer request. $who is the asker.
control-title-peer = { $who } θέλει να ξεκινήσει μια συνομιλία ομότιμου
# The card's title for a frontier model. $who is the asker, $model the model's name.
control-title-frontier = { $who } θέλει να χρησιμοποιήσει το { $model }
# The title of the dialog that asks when a Concierge Task creates a Workspace.
control-title-create-workspace = Δημιουργία χώρου εργασίας για το Concierge;

# Why Ensemblr asks, under the title.
control-why-write = Αυτός ο χώρος εργασίας ρωτά πριν ένας πράκτορας αλλάξει οτιδήποτε σε αυτόν.
# Why Ensemblr asks about a peer, under the title.
control-why-peer = Ένας ομότιμος είναι ένας δεύτερος πράκτορας που δουλεύει στο ίδιο checkout, γι' αυτό το Ensemblr ρωτά πάντα.
# Why Ensemblr asks about a frontier model, under the title.
control-why-frontier =
    Είναι μοντέλο αιχμής, που κοστίζει περισσότερο. Αν εγκρίνετε, οι πράκτορες αυτού του χώρου εργασίας μπορούν να το χρησιμοποιούν μέχρι να γίνει επανεκκίνηση του Ensemblr.

# The line that says which tab asked, when it isn't the one in front. $tab is the tab's title.
control-from-tab = Από την καρτέλα «{ $tab }»

# What a merge reaches when its base isn't known. $branch is the branch's name.
control-target-into-base = { $branch } στον βασικό του κλάδο
# What a merge reaches: the branch and the base it merges into.
control-target-merge = { $branch } → { $base }

# The primary answer on a merge's card; keep it short.
# Same as English.
control-approve-merge = Merge

# The permission card's primary answer; keep it short.
control-allow = Να επιτραπεί
# The permission card's secondary answer; keep it short.
control-deny = Άρνηση

# The answer didn't reach the daemon.
control-not-sent = Δεν ήταν δυνατή η αποστολή της απάντησής σας. Δοκιμάστε ξανά.

# What an op does, as the rest of "wants to …": the op isn't in the table.
control-action-unknown = αλλάξει κάτι σε αυτόν τον χώρο εργασίας
# What an agent wants to do, as the rest of "wants to …".
control-action-spawn-chat-tab = ανοίξει μια καρτέλα συνομιλίας
control-action-start-conversation = ξεκινήσει μια συνομιλία
control-action-send-follow-up = στείλει συμπλήρωμα σε άλλη συνομιλία
control-action-message-concierge = στείλει μήνυμα στο Concierge
control-action-close-tab = κλείσει μια καρτέλα συνομιλίας
control-action-start-terminal = ξεκινήσει ένα τερματικό
control-action-stop-terminal = σταματήσει ένα τερματικό
control-action-write-terminal = πληκτρολογήσει σε ένα τερματικό
control-action-run-queued = εκτελέσει μια εντολή στην ουρά υπολογισμών
control-action-cancel-job = ακυρώσει μια διεργασία της ουράς υπολογισμών
control-action-open-tab = ανοίξει μια καρτέλα
control-action-focus-tab = φέρει μπροστά μια καρτέλα συνομιλίας
control-action-focus-dock-tab = φέρει μπροστά ένα τερματικό
control-action-focus-panel = φέρει μπροστά έναν πίνακα
control-action-focus-workspace = μεταβεί σε άλλον χώρο εργασίας
control-action-create-workspace = δημιουργήσει έναν χώρο εργασίας
control-action-set-workspace-status = μετακινήσει αυτόν τον χώρο εργασίας στον πίνακα εργασιών
control-action-merge-pull-request = κάνει merge το pull request ή το αίτημα συγχώνευσης
control-action-set-name = μετονομάσει τη συνομιλία του
control-action-set-branch-name = μετονομάσει τον κλάδο
control-action-set-summary = ορίσει την περίληψη της συνομιλίας του
control-action-add-diff-comments = προσθέσει σχόλια αξιολόγησης
control-action-resolve-diff-comments = επιλύσει σχόλια αξιολόγησης
control-action-start-review = ξεκινήσει μια αξιολόγηση
control-action-linear-create-comment = σχολιάσει ένα ζήτημα του Linear
control-action-linear-create-issue = δημιουργήσει ένα ζήτημα στο Linear
control-action-linear-update-issue = ενημερώσει ένα ζήτημα του Linear
control-action-merge-worktree = κάνει merge ένα θυγατρικό worktree και διαγράψει τα αρχεία που αγνοεί το git εκεί
control-action-discard-worktree = απορρίψει ένα θυγατρικό worktree
control-action-kaneo-create-comment = σχολιάσει ένα ζήτημα του Kaneo
control-action-kaneo-create-issue = δημιουργήσει ένα ζήτημα στο Kaneo
control-action-kaneo-update-issue = ενημερώσει ένα ζήτημα του Kaneo
control-action-exit-plan-mode = υποβάλει ένα σχέδιο για αξιολόγηση

# The label of the Task that asks, in the dialog. Keep it short.
control-create-task = Εργασία
# The label of the Project the new Workspace goes into. Keep it short.
control-create-project = Έργο
# The label of the new Workspace's name. Keep it short.
control-create-workspace = Νέος χώρος εργασίας
