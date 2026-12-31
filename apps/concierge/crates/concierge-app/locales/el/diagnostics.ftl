## Settings > Diagnostics: the daemon, the agents, this machine, storage and logs.

# Line under the pane's top, beside the Refresh button.
diagnostics-intro = Τι αναφέρουν αυτή τη στιγμή το Concierge, τα Harnesses του και αυτό το μηχάνημα.

# Button that reads the diagnostics again; keep it short.
diagnostics-refresh = Ανανέωση

# Alert when the diagnostics couldn't be read. { $reason } is why.
diagnostics-read-failed = Δεν ήταν δυνατή η ανάγνωση των διαγνωστικών: { $reason }

# Row label: the daemon (the background service) and, in Logs, where its log goes.
# Same as English.
diagnostics-row-daemon = Daemon

# Row label: a version number.
diagnostics-row-version = Έκδοση

# Row label: how long the daemon has run.
diagnostics-row-running-for = Σε λειτουργία εδώ και

# Row label: the daemon's process.
diagnostics-row-process = Διεργασία

# Row value: the daemon's process id. { $pid } is the number.
# Same as English.
diagnostics-process-pid = pid { $pid }

# Row label: the daemon's socket path.
# Same as English.
diagnostics-row-socket = Socket

# Button that restarts the daemon's service; keep it short.
diagnostics-restart-service = Επανεκκίνηση υπηρεσίας

# Button that cancels a restart waiting for working Tasks; keep it short.
diagnostics-cancel = Άκυρο

# Note above the command that restarts the daemon from a terminal; it ends in a colon because the command follows.
diagnostics-restart-note = Περιμένει να τελειώσουν οι εργασίες που τρέχουν, όπως κάνει αυτό σε τερματικό:

# Row label: the program a Harness runs.
diagnostics-row-program = Πρόγραμμα

# Row label: whether a Harness is signed in.
diagnostics-row-signed-in = Συνδεδεμένο

# Row label: a sign-in the daemon started.
diagnostics-row-sign-in = Σύνδεση

# Status word when Claude Code isn't found; one or two words.
diagnostics-not-found = Δεν βρέθηκε

# Reason under "Not found" for Claude Code. "claude" is the program's name.
diagnostics-not-found-reason = Εγκαταστήστε το Claude Code ή προσθέστε το claude στο PATH σας.

# Row label: the sandbox that confines Tasks.
# Same as English.
diagnostics-row-sandbox = Sandbox

# Row label: the Wayland layer shell (Linux only).
# Same as English.
diagnostics-row-layer-shell = Layer shell

# Row label: the display server, Wayland or X11 (Linux only).
diagnostics-row-display-server = Διακομιστής εμφάνισης

# Row label for the global hotkey on macOS.
diagnostics-row-hotkey-macos = Καθολική συντόμευση

# Row label for the global hotkey on Linux: the GlobalShortcuts portal.
# Same as English.
diagnostics-row-hotkey-linux = GlobalShortcuts portal

# Section title: what this computer supports.
diagnostics-section-machine = Αυτό το μηχάνημα

# Section title: the login shell's environment.
diagnostics-section-environment = Περιβάλλον

# Line under the Environment title.
diagnostics-environment-line = Κάθε πράκτορας εκτελείται με το περιβάλλον του shell σύνδεσής σας. Τα διαγνωστικά δείχνουν μόνο το PATH του.

# Row value when the daemon found no login shell PATH. PATH is the environment variable's name.
diagnostics-path-none = Το δικό του: δεν βρήκε PATH από το shell σύνδεσης.

# Section title: where Concierge keeps its data.
diagnostics-section-storage = Αποθήκευση

# Size line under a storage path when the size couldn't be read.
diagnostics-storage-unmeasured = Δεν ήταν δυνατή η μέτρηση

# Button that opens the folder holding Concierge's data in the file manager.
diagnostics-open-data-folder = Άνοιγμα φακέλου δεδομένων

# Storage row label: the database.
diagnostics-storage-database = Βάση δεδομένων

# Storage row label: the Projects folder.
diagnostics-storage-projects = Έργα

# Storage row label: the Scratch folder.
diagnostics-storage-scratch = Πρόχειρος χώρος

# Section title: where the logs go.
diagnostics-section-logs = Αρχεία καταγραφής

# Tooltip on the button that copies the daemon's log path.
diagnostics-copy-path = Αντιγραφή της διαδρομής

# Where the daemon's log goes when it writes to standard error.
diagnostics-log-stderr = Το standard error όποιου το ξεκίνησε.

# Where the daemon's log goes before the daemon has answered.
diagnostics-log-pending = Εμφανίζεται μόλις απαντήσει το daemon.

# Row label: the app's own log.
diagnostics-row-this-app = Αυτή η εφαρμογή

# Where the app's log goes on Linux; it ends in a colon because a command follows.
diagnostics-app-log-journal = Standard error. Όταν ξεκινά από την επιφάνεια εργασίας, συνήθως καταλήγει στο journal της συνεδρίας σας:

# Where the app's log goes on macOS; it ends in a colon because a command follows.
diagnostics-app-log-macos = Standard error, το οποίο το macOS δεν διατηρεί. Για να το διαβάσετε, κλείστε το Concierge και ξεκινήστε το από τερματικό:

# Button that copies the whole diagnostics report to the clipboard.
diagnostics-copy-diagnostics = Αντιγραφή διαγνωστικών

# Note beside the Copy diagnostics button after a copy.
diagnostics-copied-note = Αντιγράφηκε. Τα μυστικά και οι τιμές περιβάλλοντος εκτός από το PATH παραλείπονται.

# Note beside the Copy diagnostics button before a copy.
diagnostics-copy-note = Για αναφορά σφάλματος. Τα μυστικά και οι τιμές περιβάλλοντος εκτός από το PATH παραλείπονται.

# Under the Restart button while the service restarts.
diagnostics-restart-asking = Επανεκκίνηση της υπηρεσίας…

# Under the Restart button while the daemon waits for working Tasks. { $count } is how many.
diagnostics-restart-waiting = { $count ->
    [one] Επανεκκίνηση μόλις τελειώσει { $count } εργασία…
   *[other] Επανεκκίνηση μόλις τελειώσουν { $count } εργασίες…
  }

# Under the Restart button while the daemon restarts.
diagnostics-restart-restarting = Επανεκκίνηση…

# Under the Restart button when the restart failed. { $message } is why.
diagnostics-restart-failed = Δεν ήταν δυνατή η επανεκκίνηση της υπηρεσίας. { $message }

## Status words: one or two words with a coloured dot.

# Status word: the daemon answers.
diagnostics-word-running = Σε λειτουργία

# Status word: the app is connecting to the daemon.
diagnostics-word-connecting = Σύνδεση

# Status word: the daemon doesn't answer.
diagnostics-word-not-reachable = Μη προσβάσιμο

# Status word: nothing is known yet or the daemon said nothing.
diagnostics-word-unknown = Άγνωστο

# Status word: a Harness isn't installed on this Machine.
diagnostics-word-not-installed = Δεν είναι εγκατεστημένο

# Status word: yes, signed in.
diagnostics-word-yes = Ναι

# Status word: no, not signed in.
diagnostics-word-no = Όχι

# Status word: a sign-in is waiting for the user in the browser.
diagnostics-word-waiting = Αναμονή

# Status word: a sign-in failed.
diagnostics-word-failed = Απέτυχε

# Status word: something works.
diagnostics-word-available = Διαθέσιμο

# Status word: something doesn't work here.
diagnostics-word-unavailable = Μη διαθέσιμο

# Status word: still asking.
diagnostics-word-checking = Έλεγχος

# Status word: the global hotkey is turned off.
diagnostics-word-off = Ανενεργό

## Status reasons: the sentence under a status word.

# Reason: the version of Claude Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-claude = Παλαιότερη από την { $oldest }, την παλαιότερη έκδοση που υποστηρίζει το Concierge. Ενημερώστε την με «claude update» ή με τον τρόπο που την εγκαταστήσατε

# Reason: the version of Codex, Pi or Muse Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-harness = Παλαιότερη από την { $oldest }, την παλαιότερη έκδοση που υποστηρίζει το Concierge. Ενημερώστε την με τον τρόπο που την εγκαταστήσατε

# The same, where the update is offered below. $oldest is the oldest version that works.
diagnostics-too-old-updatable = Παλαιότερη από την { $oldest }, την παλαιότερη έκδοση που υποστηρίζει το Concierge

# Reason under "Not installed". { $program } is the program's name, such as codex.
diagnostics-not-installed-reason = Το Concierge θα εντοπίσει το { $program } μόλις βρεθεί στο PATH σας

# Reason under "Yes" for Pi: what signed in means for it.
diagnostics-pi-signed-in = Προσφέρει μοντέλα από τους παρόχους σας

# Reason under "No": the sign-in button is above; the command follows after the colon.
diagnostics-sign-in-or-run = Συνδεθείτε παρακάτω ή εκτελέστε αυτό σε τερματικό:

# Reason when a Harness's program isn't installed. { $program } is its name.
diagnostics-program-missing = Το { $program } δεν είναι εγκατεστημένο

# Reason when Claude Code isn't installed. "claude" is the program's name.
diagnostics-claude-missing = Το claude δεν είναι εγκατεστημένο

# Reason under "Yes" for Claude Code. { $how } says how it is signed in.
diagnostics-signed-in-with = Με { $how }

# Reason while a sign-in waits. { $target } is the service signed in to.
diagnostics-sign-in-waiting = Σύνδεση στο { $target } μέσω του προγράμματος περιήγησης

# Reason under the portal's status when its keys can't be changed by the app.
diagnostics-portal-keys = Τα πλήκτρα του αλλάζουν στις ρυθμίσεις της επιφάνειας εργασίας

# Reason under "Off". { $switch } is an environment variable's name.
diagnostics-hotkey-off = Απενεργοποιήθηκε από το { $switch }

# Reason when the compositor has no layer shell.
diagnostics-layer-missing = Αυτός ο compositor δεν έχει, οπότε το Γρήγορο πάνελ είναι κανονικό παράθυρο

# Reason when the display server is X11, which has no layer shell.
diagnostics-layer-x11 = Το X11 δεν έχει, οπότε το Γρήγορο πάνελ είναι κανονικό παράθυρο
