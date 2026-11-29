## The Connectors panel's words (ADR 0145): the trigger's tooltip, the panel's heading and note, each group's name, each status, and why a setting can't change.

# The panel's heading.
agent-connectors-heading = Connectors για αυτή τη συνεδρία
# What the settings do, under the heading.
agent-connectors-about = Ανενεργό: ο πράκτορας δεν μπορεί να το χρησιμοποιήσει. Ερώτηση πρώτα: εγκρίνετε κάθε κλήση. Μια αλλαγή ισχύει για αυτή τη συνεδρία από την επόμενη κλήση εργαλείου.
# The list when the Harness loads none.
agent-connectors-none = Το { $harness } δεν φορτώνει Connectors σε αυτή τη συνεδρία.
# The list before the daemon said which Connectors the Session gets.
agent-connectors-listing = Τα Connectors της συνεδρίας εμφανίζονται μόλις ξεκινήσει.
# Under a list read from the repository, before the Harness reported.
agent-connectors-rest-later = Τα Connectors από τις δικές σας ρυθμίσεις εμφανίζονται μόλις ξεκινήσει η συνεδρία.
# The trigger's tooltip: how many the Session gets, once listed. Case: none.
agent-connectors-count-tip-none = Connectors για αυτή τη συνεδρία
# A group's name, by where its Connectors come from. Case: project.
agent-connectors-source-project = Το .mcp.json αυτού του αποθετηρίου
# A group's name, by where its Connectors come from. Case: local.
agent-connectors-source-local = Οι ρυθμίσεις σας για αυτό το αποθετήριο
# A group's name, by where its Connectors come from. Case: user.
agent-connectors-source-user = Οι ρυθμίσεις σας για το Claude Code
# A group's name, by where its Connectors come from. Case: plugin.
agent-connectors-source-plugin = Πρόσθετα
# A group's name, by where its Connectors come from. Case: claude-ai.
# Same as English.
agent-connectors-source-claude-ai = claude.ai
# A group's name, by where its Connectors come from. Case: managed.
agent-connectors-source-managed = Ο οργανισμός σας
# A group's name, by where its Connectors come from. Case: codex.
agent-connectors-source-codex = Οι ρυθμίσεις σας για το Codex
# A group's name, by where its Connectors come from.
agent-connectors-source-other = Άλλα
# A kind, in the icon's tooltip. Case: program-on-this-computer.
agent-connectors-kind-program-on-this-computer = Πρόγραμμα σε αυτόν τον υπολογιστή
# A kind, in the icon's tooltip. Case: app-on-this-computer.
agent-connectors-kind-app-on-this-computer = Εφαρμογή σε αυτόν τον υπολογιστή
# A kind, in the icon's tooltip. Case: online-service.
agent-connectors-kind-online-service = Διαδικτυακή υπηρεσία
# A status, under the title, for one that isn't connected.
agent-connectors-status-failed-with-error = Δεν ξεκίνησε: { $error }
# A status, under the title, for one that isn't connected. Case: needs-auth.
agent-connectors-status-needs-auth = Απαιτείται σύνδεση
# A status, under the title, for one that isn't connected. Case: pending.
agent-connectors-status-pending = Εκκίνηση
# A status, under the title, for one that isn't connected. Case: disabled.
agent-connectors-status-disabled = Απενεργοποιήθηκε στις ρυθμίσεις του Harness
# A status, under the title, for one that isn't connected. Case: unknown.
agent-connectors-status-unknown = Η κατάσταση εμφανίζεται μόλις ξεκινήσει η συνεδρία
# Why a setting can't change, for `agent`'s Connectors.
agent-connectors-locked-harness-skips-gate = Το { $harness } εκτελεί ορισμένα εργαλεία χωρίς να ρωτήσει το Ensemblr, γι' αυτό δεν μπορεί να οριστεί εδώ.
# What each setting does, in its picker.
agent-connectors-allowed-does = Τα εργαλεία του εκτελούνται όπως επιτρέπει η Λειτουργία δικαιωμάτων του χώρου εργασίας
# Ask first.
agent-connectors-ask-first-does = Εγκρίνετε κάθε κλήση, σε κάθε Λειτουργία δικαιωμάτων
# Off.
agent-connectors-off-does = Τα εργαλεία του απορρίπτονται· ξεκινά κανονικά

# The trigger's tooltip: how many the Session gets, once listed.
agent-connectors-count-tip = { $count ->
        [one] { $count } Connector σε αυτή τη συνεδρία
       *[other] { $count } Connectors σε αυτή τη συνεδρία
    }

# How many tools, after the title.
agent-connectors-tools = { $count ->
        [one] { $count } εργαλείο
       *[other] { $count } εργαλεία
    }

# A status, under the title, for a Connector that didn't start, when no error is known.
agent-connectors-status-failed = Δεν ξεκίνησε
