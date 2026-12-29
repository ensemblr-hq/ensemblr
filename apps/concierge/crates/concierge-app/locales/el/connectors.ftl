## Connectors: Settings' section, the Task's popover, a Project's and an Automation's list, and the Ensemblr Bridge.

# Settings' Connectors section, the line under its title.
connectors-intro = Τα Connectors δίνουν στις εργασίες τα εργαλεία τους. Ένα επιτρεπόμενο Connector λειτουργεί σε κάθε επίπεδο πρόσβασης.

# Settings, under the defaults' title: what the three settings do.
connectors-defaults-line = Ό,τι παίρνει κάθε εργασία, εκτός αν το έργο της, ο αυτοματισμός της ή η ίδια η εργασία επιλέξει διαφορετικά.

# Settings, before any Claude Code session has reported its servers.
connectors-empty = Τα Connectors σας εμφανίζονται εδώ μόλις ξεκινήσει μια εργασία και ο πράκτοράς της τα καταγράψει.

# Settings, on a computer without Claude Code.
connectors-no-claude-code = Τα δικά του Connectors του Claude Code και αυτά του claude.ai είναι ανενεργά εδώ: το Claude Code δεν είναι εγκατεστημένο σε αυτόν τον υπολογιστή. Εγκαταστήστε το για να τα χρησιμοποιήσετε.

# Under a Program on this computer that isn't Off.
connectors-program-warning = Εκτελείται σε αυτόν τον υπολογιστή με τα δικαιώματά σας. Οι εργασίες σε οποιοδήποτε επίπεδο πρόσβασης μπορούν να το χρησιμοποιήσουν για να φτάσουν στα αρχεία σας.

# Under a Connector that needs signing in. The command stays as it is.
connectors-sign-in = Συνδεθείτε σε αυτό με `/mcp` στο Claude Code.

# Under a Codex app that needs signing in. The command stays as it is.
connectors-codex-sign-in = Συνδεθείτε στο Codex με `codex login`.

# Shown when Concierge's background service is older than the app.
connectors-unsupported = Η υπηρεσία παρασκηνίου του Concierge είναι παλαιότερη από αυτήν την εφαρμογή. Επανεκκινήστε την για να δείτε εδώ τα Connectors σας.

# The row for every Connector a scope doesn't name.
connectors-others = Άλλα Connectors

# The Task's Connectors popover, under the list. $agent is Claude Code or Codex.
connectors-task-note = Η διεύρυνση της πρόσβασης των Connectors περιμένει να τελειώσει ο γύρος· κάθε άλλη αλλαγή σταματά αμέσως τον { $agent } σε αυτήν την εργασία. Το επόμενο μήνυμά σας τον ξεκινά ξανά.

# The Automation editor's Connectors section.
connectors-automation-line = Ό,τι παίρνει κάθε εκτέλεση. Απενεργοποιήστε τα Άλλα Connectors για να περιορίσετε μια εκτέλεση σε όσα χρειάζεται.

# A Project's Connectors list, under its title.
connectors-project-line = Ό,τι παίρνει κάθε εργασία σε αυτό το έργο, εκτός αν η εργασία επιλέξει διαφορετικά. Κάθε εργασία παίρνει μια αλλαγή την επόμενη φορά που ξεκινά ο πράκτοράς της.

# Tooltip on the Allowed choice.
connectors-hint-allowed = Ο πράκτορας το χρησιμοποιεί και ισχύει η λειτουργία έγκρισης της εργασίας

# Tooltip on the Ask first choice.
connectors-hint-ask-first = Κάθε κλήση ρωτά πρώτα, ακόμη και σε Αυτόματη λειτουργία

# Tooltip on the Off choice.
connectors-hint-off = Ο πράκτορας δεν το παίρνει

# Where a Connector comes from, quiet text on its row. $plugin is the plugin's name.
connectors-origin-plugin = Πρόσθετο { $plugin }

# Under a Connector that didn't start.
connectors-couldnt-connect = Δεν ήταν δυνατή η σύνδεση. Το Concierge δοκιμάζει ξανά με την επόμενη εργασία.

# A Connector's status, next to a dot.
connectors-status-connected = Συνδεδεμένο

# A Connector's status, next to a dot.
connectors-status-needs-sign-in = Απαιτεί σύνδεση

# A Connector's status, next to a dot.
connectors-status-didnt-start = Δεν ξεκίνησε

# A Connector's status, next to a dot.
connectors-status-starting = Εκκίνηση

# A Connector's status when the Codex app turned it off.
connectors-status-off-in-codex = Απενεργοποιημένο στο Codex

# A Connector's status when Claude Code turned it off.
connectors-status-off-in-claude-code = Απενεργοποιημένο στο Claude Code

# How many tools a Connector offers, on its row. $count is a number.
connectors-tools = { $count ->
    [0] Κανένα εργαλείο
    [one] 1 εργαλείο
   *[other] { $count } εργαλεία
}

# Where a Program runs, on its row. $location is a command, shown in code.
connectors-location-runs = Εκτελεί `{ $location }`

# Where an online service or app is, on its row. $location is a URL, shown in code.
connectors-location-at = Στο `{ $location }`

# Tag on a tool that only reads.
connectors-hint-read-only = Μόνο ανάγνωση

# Tag on a tool that can delete things.
connectors-hint-can-delete = Μπορεί να διαγράψει

# How many Connectors a Task gets, in the Task's header button. $count is a number.
connectors-count = { $count ->
    [0] Κανένα Connector
    [one] 1 Connector
   *[other] { $count } Connectors
}

# The first choice of a Connector's setting picker.
connectors-default = Προεπιλογή

# A Connector's picker button while it follows the default. $setting is Allowed, Ask first or Off.
connectors-default-shown = Προεπιλογή · { $setting }

# Under the Default choice. $setting is Allowed, Ask first or Off.
connectors-default-detail = Ακολουθεί την προεπιλογή, τώρα: { $setting }

# The Other Connectors row, under its title.
connectors-others-line = Κάθε Connector που δεν έχει οριστεί παραπάνω, και όσα προστεθούν αργότερα.

# Other Connectors' first choice.
connectors-follow-default = Ακολούθηση της προεπιλογής

# Under the first choice of Other Connectors.
connectors-follow-default-detail = Το καθένα ακολουθεί την προεπιλογή, όπως χωρίς αυτήν τη λίστα

# Under the Off choice of Other Connectors.
connectors-off-others-detail = Μόνο τα Connectors που ορίστηκαν παραπάνω, και κανένα που θα προστεθεί αργότερα

# Title of a Project's Connectors dialog. $name is the Project's name.
connectors-project-title = Connectors για «{ $name }»

# Title of the Task header's Connectors popover.
connectors-task-title = Connectors για αυτήν την εργασία

# Button in that popover; opens Settings. Keep it short.
connectors-defaults-button = Προεπιλογές…

# Tooltip on that button.
connectors-defaults-tip = Άνοιγμα της ενότητας Connectors στις Ρυθμίσεις

# Button that restarts Concierge's background service.
connectors-restart-service = Επανεκκίνηση υπηρεσίας

# Tooltip on that button.
connectors-restart-service-tip = Επανεκκινεί την υπηρεσία παρασκηνίου του Concierge, μετά από κάθε εργασία που τρέχει

## The Ensemblr Bridge Connector.

# The Bridge row, while it is Off.
connectors-ensemblr-off-unless = Ανενεργό, εκτός αν το ενεργοποιήσετε.

# The Bridge row, while it isn't Off.
connectors-ensemblr-warning = Ξεκινά και καθοδηγεί πράκτορες του Ensemblr σε αυτόν τον υπολογιστή, οι οποίοι εκτελούνται χωρίς sandbox. Μια εργασία σε οποιοδήποτε επίπεδο πρόσβασης μπορεί να το χρησιμοποιήσει για να αλλάξει τα αποθετήριά σας.

# Label of the Bridge Task picker.
connectors-ensemblr-bridge-label = Τα μηνύματα από το Ensemblr πηγαίνουν στην

# Under the picker while a Task takes the messages.
connectors-ensemblr-bridge-hint = Τα μηνύματα των πρακτόρων του Ensemblr πηγαίνουν στην εργασία που ξεκίνησε ή καθοδήγησε τελευταία το δέντρο συνεδριών του πράκτορα. Η εργασία Bridge παίρνει μόνο τα υπόλοιπα, όταν είναι ελεύθερη, και ξεκινά τον επόμενο γύρο της.

# Under the Bridge Task picker while that Task's Ensemblr Connector is Off.
connectors-ensemblr-bridge-off = Το Connector του Ensemblr είναι ανενεργό για αυτήν την εργασία, οπότε δεν λαμβάνει μηνύματα. Μέχρι να το ενεργοποιήσετε, γίνονται ειδοποιήσεις στο Ensemblr.

# Above the Composer while Ensemblr waits for the user to confirm a write.
connectors-ensemblr-confirming = Το Ensemblr ζητά επιβεβαίωση. Ανοίξτε το Ensemblr για να απαντήσετε.

# Under the picker while no Task takes the messages.
connectors-ensemblr-no-bridge-hint = Τα μηνύματα των πρακτόρων του Ensemblr πηγαίνουν στην εργασία που ξεκίνησε ή καθοδήγησε τελευταία το δέντρο συνεδριών του πράκτορα. Χωρίς εργασία Bridge, ένα μήνυμα που δεν το παίρνει κανείς αποθηκεύεται στο Ensemblr ως ειδοποίηση.

# The picker's choice of no Task.
connectors-ensemblr-none = Καμία

# Under that choice.
connectors-ensemblr-none-detail = Απενεργοποιεί μόνο την εναλλακτική για μηνύματα που καμία εργασία δεν παίρνει

# The picker's button for a Task this computer doesn't list.
connectors-ensemblr-unknown-task = Εργασία που δεν εμφανίζεται εδώ

# Starts the notice when a pick is refused.
connectors-ensemblr-bridge-refused = Δεν ήταν δυνατή η αλλαγή προορισμού των μηνυμάτων του Ensemblr

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-running = Το Ensemblr εκτελείται

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-running = Το Ensemblr δεν εκτελείται

# Status of the Ensemblr Bridge in Settings. $ensemblr and $concierge are version numbers.
connectors-ensemblr-version-mismatch = Το Ensemblr { $ensemblr } και το Concierge { $concierge } πρέπει να συμφωνούν. Ενημερώστε και τα δύο.

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-answering = Το Ensemblr δεν απάντησε

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-untrusted = Το Ensemblr έχει αποκλειστεί για λόγους ασφαλείας

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-running = Εκτελείται

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-not-running = Δεν εκτελείται

## The composer's Ensemblr Bridge button and its menu.

# The menu's text under its title.
connectors-bridge-about = Ο Claude σε αυτήν την εργασία μπορεί να ξεκινά και να καθοδηγεί πράκτορες του Ensemblr στα έργα Ensemblr που συνδέετε εδώ, και σε κανένα άλλο.

# The menu's setting label.
connectors-bridge-setting-label = Για αυτήν την εργασία

# The menu, while the Task links Projects and the Bridge is Off.
connectors-bridge-off-with-links = Το Ensemblr Bridge είναι ανενεργό για αυτήν την εργασία, οπότε ο Claude δεν φτάνει ακόμα σε αυτά.

# The button's text beside the e: the first Project and how many more. $first is a name, $count a number.
connectors-bridge-label-more = { $first } +{ $count }

# The button's text while the Bridge is Off. $label is a name, or a name and a count.
connectors-bridge-label-off = { $label } · Ανενεργό

# Tooltip on the button when the Task links nothing. $no_links is the sentence about linking a Project.
# Same as English.
connectors-bridge-tip-no-links = Ensemblr Bridge. { $no_links }

# Tooltip while the Bridge is Off. $names lists Projects.
connectors-bridge-tip-off = Το Ensemblr Bridge είναι ανενεργό για αυτήν την εργασία. Ενεργοποιήστε το για να φτάσετε σε: { $names }.

connectors-bridge-tip-pending = Συνδεδεμένη με { $names }.

# Tooltip while Ensemblr isn't running. $word says how Ensemblr is; $names lists Projects.
connectors-bridge-tip-not-running = { $word }. Αυτή η εργασία φτάνει σε { $names } μόλις εκτελεστεί.

# Tooltip while every call asks first. $names lists Projects.
connectors-bridge-tip-ask-first = Ο Claude σε αυτήν την εργασία μπορεί να εργαστεί στα { $names } μέσω του Ensemblr, ρωτώντας πρώτα εσάς.

# Tooltip while the Bridge is on. $names lists Projects.
connectors-bridge-tip-on = Ο Claude σε αυτήν την εργασία μπορεί να εργαστεί στα { $names } μέσω του Ensemblr.

# Two or three Project names. $first is a comma-separated list, $last the final name.
connectors-bridge-names-few = { $first } και { $last }

# More than three Project names. $shown is a comma-separated list, $count the rest.
connectors-bridge-names-more = { $shown } και άλλα { $count }

## Linking Ensemblr Projects to a Concierge Project or Task.

# Title of the Project screen's section.
connectors-links-section-title = Έργα Ensemblr

# Under that title.
connectors-links-project-line = Κάθε εργασία σε αυτό το έργο μπορεί να φτάσει σε αυτά τα έργα Ensemblr μέσω του Ensemblr Bridge, επιπλέον όσων συνδέει η ίδια.

# Tag on a linked Project this computer doesn't have.
connectors-links-not-here = Όχι σε αυτόν τον υπολογιστή

# Tooltip on a Project linked by the Task's own Project.
connectors-links-from-project = Συνδέθηκε από το έργο αυτής της εργασίας. Αλλάξτε το εκεί.

# Quiet tag on such a row. Keep it short.
connectors-links-from-project-note = Από το έργο

# What a Task's row both it and its Project link says after its name.
connectors-links-both-note = Εργασία και έργο

# Shown when nothing is linked.
connectors-links-no-links = Συνδέστε ένα έργο Ensemblr για να το χρησιμοποιήσετε.

# Shown when Ensemblr has no Projects.
connectors-links-no-projects = Το Ensemblr δεν έχει ακόμα έργα.

# Shown while the list loads.
connectors-links-loading = Ανάγνωση των έργων του Ensemblr…

# Starts the notice when reading the list failed.
connectors-links-couldnt-read = Δεν ήταν δυνατή η ανάγνωση των έργων του Ensemblr

# Retry button after a failed read. Keep it short.
connectors-links-try-again = Επανάληψη

# The tip of the button that reads Ensemblr's Projects again, to find one added since.
connectors-links-refresh = Ανανέωση των έργων Ensemblr

# Starts the notice when a change was refused.
connectors-links-refused = Δεν ήταν δυνατή η αλλαγή των συνδεδεμένων έργων Ensemblr

# Placeholder of the search field.
connectors-links-search = Σύνδεση έργου Ensemblr…

# Shown when a search finds nothing.
connectors-links-no-match = Κανένα άλλο έργο Ensemblr δεν ταιριάζει.

# Tooltip on a linked Project's remove button.
connectors-links-unlink = Αποσύνδεση

# Screen reader label of that button. $name is the Project's name.
connectors-links-unlink-named = Αποσύνδεση του { $name }

# The tip of the remove button on such a row.
connectors-links-unlink-own = Αφαίρεση του συνδέσμου της εργασίας. Ο σύνδεσμος του έργου θα παραμείνει.

# The accessible name of that button.
connectors-links-unlink-own-named = Αφαίρεση του συνδέσμου αυτής της εργασίας με το { $name }

# Under the offered Projects when more match. $count is a number.
connectors-links-more = { $count ->
    [one] Ακόμα 1. Πληκτρολογήστε για να το βρείτε.
   *[other] Ακόμα { $count }. Πληκτρολογήστε για να τα βρείτε.
}

# Why no new link can be picked while Ensemblr and Concierge versions differ. $word says how Ensemblr is.
connectors-links-unavailable-mismatch = { $word }. Μετά μπορείτε να συνδέσετε άλλο από τα έργα του.

# Why no new link can be picked while Ensemblr is blocked. $word says how Ensemblr is.
connectors-links-unavailable-untrusted = { $word }. Οι Ρυθμίσεις εξηγούν τον λόγο.

# Why no new link can be picked while Ensemblr is closed or silent. $word says how Ensemblr is.
connectors-links-unavailable-open-it = { $word }. Ανοίξτε το για να συνδέσετε άλλο από τα έργα του.

# A Connector's kind: a service reached over the internet. Keep it short.
connectors-kind-online-service = Διαδικτυακή υπηρεσία

# A Connector's kind: an app installed on this computer. Keep it short.
connectors-kind-app-on-this-computer = Εφαρμογή σε αυτόν τον υπολογιστή

# A Connector's kind: a program that runs on this computer. Keep it short.
connectors-kind-program-on-this-computer = Πρόγραμμα σε αυτόν τον υπολογιστή
