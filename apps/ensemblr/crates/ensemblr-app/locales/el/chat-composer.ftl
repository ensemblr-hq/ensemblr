## The composer: placeholders, the send key hint, the tray, the queue, the popups, the model picker and the context gauge.

# The empty field, in a draft tab and a Session's alike.
# $forge is github, gitlab or other; the field names the Project's own request kind.
chat-composer-placeholder = { $forge ->
    [github] Μήνυμα στον πράκτορα. @ αρχείο ή συνομιλία, # για επισύναψη ζητήματος ή pull request, / εντολές, ! κέλυφος
    [gitlab] Μήνυμα στον πράκτορα. @ αρχείο ή συνομιλία, # για επισύναψη ζητήματος ή αιτήματος συγχώνευσης, / εντολές, ! κέλυφος
   *[other] Μήνυμα στον πράκτορα. @ αρχείο ή συνομιλία, # για επισύναψη ζητήματος, pull request ή αιτήματος συγχώνευσης, / εντολές, ! κέλυφος
}

# The line in the box while the draft is a `!` shell command.
chat-composer-shell-cue = Εκτελείται σε νέο τερματικό στο Dock. Ο πράκτορας το παρακολουθεί.

# Send's tooltip while the draft is a `!` shell command.
chat-composer-run-in-dock = Εκτέλεση στο Dock

# Send with a `!` and no command after it.
chat-composer-shell-empty = Πληκτρολογήστε μια εντολή μετά το !, και μετά στείλτε.

# The composer's accessible name.
chat-composer-field = Μήνυμα

# The Send button.
chat-composer-send = Αποστολή

# The Stop button.
chat-composer-stop = Διακοπή

# Stop's tooltip.
chat-composer-stop-tooltip = Διακοπή του γύρου

# The attach button's tooltip.
chat-composer-attach = Επισύναψη αρχείων

# A tray item's remove button.
chat-composer-remove = Αφαίρεση

# An attachment chip's tooltip while the daemon stores it.
chat-composer-still-attaching = Ανοίγει μόλις επισυναφθεί

# The opened tray's way back to two rows.
chat-composer-fewer-attachments = Εμφάνιση λιγότερων

# The tooltip on the problem strip's close button.
chat-composer-dismiss = Απόρριψη

# A token's mark while the daemon stores it.
chat-composer-storing = Επισύναψη…

# The `#` popup with neither Linear nor GitHub to ask.
chat-composer-no-tracker = Δεν είναι συνδεδεμένο σύστημα παρακολούθησης ζητημάτων

# The `#` popup when no issue or pull request matches.
chat-composer-no-issues = Κανένα ζήτημα, pull request ή αίτημα συγχώνευσης δεν ταιριάζει

# The `#` popup while the daemon looks for issues and pull requests.
chat-composer-listing-issues = Αναζήτηση ζητημάτων, pull requests και αιτημάτων συγχώνευσης…

# The `/` popup when what was typed matches none.
chat-composer-no-commands = Καμία εντολή με / δεν ταιριάζει

# The `/` popup when the agent listed none to match.
chat-composer-none-listed = Αυτός ο πράκτορας δεν έχει δηλώσει εντολές με /

# The `/` popup while the daemon looks up the agent's commands.
chat-composer-listing-commands = Αναζήτηση εντολών με /…

# The `@` popup with nothing to list.
chat-composer-no-files = Κανένα αρχείο δεν ταιριάζει

# The `@` popup when the search failed.
chat-composer-search-failed = Δεν ήταν δυνατή η αναζήτηση αρχείων

# The `@` popup while the index is still being built and nothing matched yet.
chat-composer-indexing-none = Ευρετηρίαση αρχείων: δεν ταιριάζει ακόμη κανένα

# The `@` popup while the index is still being built.
chat-composer-indexing = Η ευρετηρίαση συνεχίζεται: μπορεί να ταιριάζουν και άλλα αρχεία

# The `@` popup past the index's cap.
chat-composer-capped = Έχει ευρετηριαστεί μόνο μέρος αυτού του worktree

# Why something couldn't go to the daemon.
chat-composer-not-connected = Δεν υπάρχει σύνδεση με το daemon, γι' αυτό δεν στάλθηκε τίποτα.

# Send while an attachment is still on its way.
chat-composer-still-storing = Περιμένετε να ολοκληρωθούν οι επισυνάψεις και μετά στείλτε.

# A file on this computer that couldn't be read to send to another one.
chat-composer-unreadable = Δεν ήταν δυνατή η ανάγνωση του αρχείου για αποστολή.

# A folder dropped on a chat whose Workspace is on another computer.
chat-composer-folder-remote = Ένας φάκελος αυτού του υπολογιστή δεν μπορεί να σταλεί σε χώρο εργασίας άλλου υπολογιστή. Επισυνάψτε αρχεία ή επιλέξτε φάκελο σε εκείνον τον υπολογιστή.

# A pasted picture that couldn't be kept.
chat-composer-picture-unkept = Δεν ήταν δυνατή η διατήρηση της εικόνας που επικολλήσατε.
# An attachment refused while its Workspace moves to another Environment.
chat-composer-switching = Δεν μπορείτε να επισυνάψετε κάτι όσο ο χώρος εργασίας αλλάζει περιβάλλον. Δοκιμάστε ξανά όταν τελειώσει.

# Edit on a queued message that has already left the queue.
chat-composer-queued-gone = Το μήνυμα έφυγε ήδη από την ουρά. Το πρόχειρό σας δεν άλλαξε.

# A message refused because the Workspace blocks follow-ups.
chat-composer-blocked = Εκτελείται ένας γύρος και τα συμπληρώματα περιμένουν να τελειώσει. Στείλτε ξανά τότε ή χρησιμοποιήστε την Άμεση αποστολή.

# Retry or Edit prompt on a turn whose prompt the window no longer holds.
chat-composer-prompt-gone = Το prompt αυτού του γύρου δεν είναι φορτωμένο. Κάντε κύλιση μέχρι εκεί και δοκιμάστε ξανά.

# The Continue recovery button label.
chat-composer-continue = Συνέχεια

# The strip's word on a queue a stop or a failure held.
chat-composer-parked = Σε αναμονή: ο γύρος σταμάτησε. Η Συνέχιση τα στέλνει με τη σειρά.

# Resume.
chat-composer-resume = Συνέχιση

# A queued message's buttons.
chat-composer-edit-queued = Επεξεργασία

# Send a queued message at once, out of its turn.
chat-composer-send-queued-now = Άμεση αποστολή

# A queued message's grip.
chat-composer-drag-queued = Σύρετε για αλλαγή σειράς

# The model picker's button when the tab runs on the Harness's default.
chat-composer-default-model = Προεπιλεγμένο μοντέλο

# The model picker's accessible name.
chat-composer-pick-model = Επιλογή μοντέλου

# The catalogue not there yet.
chat-composer-no-models = Τα μοντέλα φορτώνονται μόλις απαντήσει το daemon

# The gauge's popover title.
chat-composer-context = Παράθυρο περιβάλλοντος

# The gauge of a window that was never measured.
chat-composer-not-measured = Δεν έχει μετρηθεί ακόμη

# Before an empty chat's suggested summaries of the Workspace's earlier chats.
chat-composer-earlier-chats = Προηγούμενες συνομιλίες

# An attachment chip's tooltip: what a click on it opens. $name is the attachment.
chat-composer-open-attachment = Άνοιγμα του { $name }
# A folder chip's tooltip: a click shows it in the file manager.
chat-composer-reveal-attachment = Εμφάνιση του { $name } στον διαχειριστή αρχείων
# A Linear issue chip's tooltip: a click opens it in the Issues view.
chat-composer-open-in-linear = Άνοιγμα του { $name } στο Linear
# A GitHub issue or pull request chip's tooltip.
chat-composer-open-in-browser = Άνοιγμα του { $name } στον browser
# A Session chip's tooltip: a click brings its tab to the front.
chat-composer-show-chat = Μετάβαση στο { $name }
# A terminal chip's tooltip: a click shows it in the Dock.
chat-composer-show-terminal = Εμφάνιση του { $name } στο Dock
# The tray's count of the cards past its two rows; keep it short.
chat-composer-more-attachments = +{ $count } ακόμη

# A `#` row's tag for an issue that is closed. $forge is github, gitlab or other; GitHub and GitLab are product names.
chat-composer-issue-closed-tag = { $forge ->
    [github] Κλειστό ζήτημα GitHub
    [gitlab] Κλειστό ζήτημα GitLab
   *[other] Κλειστό ζήτημα
}
# A `#` row's tag for a Linear issue when its organization has no name; Linear is a product name.
# Same as English.
chat-composer-linear = Linear
# A `#` row's tag for a Linear issue: its organization, a dot and its state as its team names it.
chat-composer-linear-tag = { $organization } · { $state }
# A `#` row's tag for a pull request, which says its state in words as its mark does in shape.
# Same as English.
chat-composer-pull-request = { $forge ->
    [gitlab] Αίτημα συγχώνευσης
   *[other] Pull request
}
chat-composer-pull-request-draft = { $forge ->
    [gitlab] Πρόχειρο αίτημα συγχώνευσης
   *[other] Πρόχειρο pull request
}
chat-composer-pull-request-merged = { $forge ->
    [gitlab] Αίτημα συγχώνευσης με merge
   *[other] Pull request με merge
}
chat-composer-pull-request-closed = { $forge ->
    [gitlab] Κλειστό αίτημα συγχώνευσης
   *[other] Κλειστό pull request
}
# An `@` row's tag for another Session: what it is in its delegation tree, and whether its tab is closed.
chat-composer-tag-chat = Συνομιλία
chat-composer-tag-chat-closed = Κλειστή συνομιλία
# Same as English.
chat-composer-tag-manager = Manager
chat-composer-tag-manager-closed = Κλειστό Manager
# Same as English.
chat-composer-tag-leaf = Leaf
chat-composer-tag-leaf-closed = Κλειστό Leaf

# The queue's strip, over its messages. $count is how many.
chat-composer-queued = { $count ->
    [one] { $count } μήνυμα σε ουρά
   *[other] { $count } μηνύματα σε ουρά
}
# Why another Harness's model is disabled once a Session has sent. $model is the model.
chat-composer-other-harness = Ξεκινήστε νέα συνομιλία για να χρησιμοποιήσετε το { $model }

# A thinking level's name.
chat-composer-level-low = Χαμηλό
chat-composer-level-medium = Μεσαίο
chat-composer-level-high = Υψηλό
chat-composer-level-xhigh = Πολύ υψηλό
chat-composer-level-max = Μέγιστο

# The send key's hint when Enter sends.
chat-composer-send-hint-enter = ↵ αποστολή · ⇧↵ νέα γραμμή
# The send key's hint when the secondary key sends. $key is the key glyph, ⌘↵ or Ctrl+↵.
chat-composer-send-hint-mod-enter = { $key } αποστολή · ↵ νέα γραμμή

# Send's tooltip when a plain click starts a turn.
chat-composer-send-does-start = Αποστολή
# Send's tooltip when a plain click steers the running turn.
chat-composer-send-does-steer = Αποστολή στον γύρο που εκτελείται. Σε ουρά με ⌥↵
# Send's tooltip when a plain click queues the message.
chat-composer-send-does-queue = Σε ουρά για μετά από αυτόν τον γύρο. Άμεση αποστολή με ⌘⇧↵
# Send's tooltip when follow-ups wait for the turn.
chat-composer-send-does-refuse = Τα συμπληρώματα περιμένουν να τελειώσει ο γύρος. Άμεση αποστολή με ⌘⇧↵

# Tokens used of the window's, in the gauge's popover. $used and $window are formatted counts.
chat-composer-tokens = { $used } από { $window }
# The share used, as the gauge's button shows it; keep it short.
# Same as English.
chat-composer-percent = { $percent }%
# The share used, in the gauge's popover.
chat-composer-percent-used = { $percent }% σε χρήση
# The gauge's tooltip and accessible name when the window was never measured.
chat-composer-gauge-unmeasured = Παράθυρο περιβάλλοντος: δεν έχει μετρηθεί ακόμη
# The gauge's tooltip and accessible name. $percent is the share used.
chat-composer-gauge = Παράθυρο περιβάλλοντος: { $percent }% σε χρήση
# A suggested summary's tooltip. $title is its whole title, $ago how old it is.
chat-composer-attach-summary = Επισύναψη της περίληψης του «{ $title }», αποθηκευμένης { $ago }

# Send's tooltip. $does is what a click does, $hint the key hint.
chat-composer-send-tip = { $does } · { $hint }
# A problem strip's sentence with the Harness's reason after it. $sentence has no final full stop.
chat-composer-with-reason = { $sentence }: { $reason }
chat-composer-open-in-kaneo = Άνοιγμα { $name } στο Kaneo
chat-composer-open-in-issues = Άνοιγμα του { $name } στην προβολή Ζητήματα
