## The timeline: durations, counts, the work line, an answer's actions, picture placeholders and shell lines.

# A call that waits for the user's answer, beside its diamond. Keep it short.
ui-timeline-waiting-for-you = Αναμονή για εσάς

# How long a call took, under a second: less than a tenth of a second. "s" is seconds. Keep it short.
ui-timeline-duration-under-a-tenth = <0,1δ

# How long a call took under ten seconds, one decimal: "0.4s". $secs is whole seconds, $tenth one digit. Keep it short.
ui-timeline-duration-tenths = { $secs },{ $tenth }δ

# How long a call took under a minute: "12s". Keep it short.
ui-timeline-duration-seconds = { $secs }δ

# How long a call took under an hour: "2m 11s" (minutes, seconds). Keep it short.
ui-timeline-duration-minutes = { $minutes }λ { $secs }δ

# How long a call took an hour or more: "1h 2m" (hours, minutes). Keep it short.
ui-timeline-duration-hours = { $hours }ω { $minutes }λ

# A turn's running clock under a minute: "12s". Keep it short.
ui-timeline-elapsed-seconds = { $secs }δ

# A turn's running clock under an hour: "3m 05s". $secs is padded to two digits. Keep it short.
ui-timeline-elapsed-minutes = { $minutes }λ { $secs }δ

# A turn's running clock of an hour or more: "1h 02m". $minutes is padded to two digits. Keep it short.
ui-timeline-elapsed-hours = { $hours }ω { $minutes }λ

# A count of tool calls in a work line: "4 tool calls".
ui-timeline-tool-calls = { $count ->
    [one] { $count } κλήση εργαλείου
   *[other] { $count } κλήσεις εργαλείων
}

# A count of a sub-agent's steps: "14 steps".
ui-timeline-steps = { $count ->
    [one] { $count } βήμα
   *[other] { $count } βήματα
}

# A diff summary's head over the changed files: "3 files changed".
ui-timeline-files-changed = { $count ->
    [one] { $count } αρχείο άλλαξε
   *[other] { $count } αρχεία άλλαξαν
}

# The control under a folded file grid. With exactly two files it says both.
ui-timeline-show-all-files = { $count ->
    [2] Εμφάνιση και των δύο αρχείων
   *[other] Εμφάνιση και των { $count } αρχείων
}

# The chip that ends a folded diff summary's row, for the files left out: "9 more". No "+", which would read as an added-lines count. Keep it short.
ui-timeline-more-files = { $count } ακόμη

# The control under a file grid shown whole, which folds it again. Keep it short.
ui-timeline-show-fewer = Λιγότερα

# The tooltip of a file grid's controls once it shows whole.
ui-timeline-fold-files = Σύμπτυξη στην πρώτη σειρά

# A settled turn's work line: "Worked for 9s · 4 tool calls". $time is a stopwatch time, $calls the tool-call count.
ui-timeline-worked = Εργάστηκε για { $time } · { $calls }

# What failed on the way, after the work line's headline: "1 failed". Keep it short.
ui-timeline-failed = { $count } απέτυχαν

# What an image read's placeholder says while its picture is found.
ui-timeline-loading = Φόρτωση…

# A picture's size in pixels: "1920 × 1080".
ui-timeline-pixels = { $width } × { $height }

# A thinking block's line once it is done and its length isn't known.
ui-timeline-thought = Σκέφτηκε

# A thinking block's line once it is done: "Thought for 12s". $time is a duration.
ui-timeline-thought-for = Σκέφτηκε για { $time }

# A sub-agent card's facts: "14 steps · 2m 11s". $steps is the step count, $time a stopwatch time.
ui-timeline-sub-agent-facts = { $steps } · { $time }

# The tooltip of the Stop button on a running Subagent's row, which stops that one alone.
ui-timeline-stop-sub-agent = Διακοπή αυτού του υποπράκτορα

# The button on the line of a shell command that holds the turn: the command goes on beside the conversation.
ui-timeline-move-to-background = Μεταφορά στο παρασκήνιο
# The tooltip of that button: what a press does.
ui-timeline-move-to-background-tip = Η εντολή συνεχίζει να εκτελείται και ο πράκτορας προχωρά.

# The task list's line: "Tasks · 3 of 7 done".
ui-timeline-tasks = Εργασίες · { $done } από { $all } ολοκληρώθηκαν

# A test run's line when nothing failed: "612 passed".
ui-timeline-tests-passed = { $passed } πέρασαν

# A test run's line when some failed: "612 passed · 2 failed".
ui-timeline-tests-passed-failed = { $passed } πέρασαν · { $failed } απέτυχαν

# A rate limit's line while it counts down: "Resets in 1:42:10". $left is the countdown clock.
ui-timeline-resets-in = Επαναφορά σε { $left }

# What an answer cut short by a stop ends with.
ui-timeline-stopped = Διακόπηκε πριν ολοκληρωθεί.

# What a prompt on its way says under it.
ui-timeline-sending = Αποστολή…

# The label over a call's raw input in the plain preset. Keep it short.
ui-timeline-details = Λεπτομέρειες

# The label over an opened call's input. Keep it short.
ui-timeline-input = Είσοδος

# The label over an opened call's output. Keep it short.
ui-timeline-output = Έξοδος

# What a call cut to its start says under it.
ui-timeline-shown-first = Εμφανίζονται τα πρώτα 2 KB.

# A long prompt's way to the rest. Keep it short.
ui-timeline-show-more = Περισσότερα

# A long prompt's way back to its start. Keep it short.
ui-timeline-show-less = Λιγότερα

# The final answer's copy button. Keep it short.
ui-timeline-copy = Αντιγραφή

# The final answer's copy button once pressed. Keep it short.
ui-timeline-copied = Αντιγράφηκε

# The final answer's menu row that copies it without Markdown.
ui-timeline-copy-plain = Αντιγραφή ως απλό κείμενο

# The tooltip of the final answer's menu of other ways to copy.
ui-timeline-more-copy = Περισσότεροι τρόποι αντιγραφής

# A checkpoint's action, which restores the chat to it. Keep it short.
ui-timeline-restore = Επαναφορά

# The tooltip of Restore on a diff summary's head: what the press does to the files.
ui-timeline-restore-tip = Επαναφορά των αρχείων όπως ήταν πριν από αυτόν τον γύρο

# A branchable prompt's action. Keep it short.
ui-timeline-branch = Διακλάδωση από εδώ

# The tooltip of a prompt's branch action: what the press makes.
ui-timeline-branch-tip = Διακλάδωση από εδώ: ένας νέος κλάδος συνεδρίας που κρατά τη συνομιλία μέχρι αυτήν την εντολή

# The accessible description of a prompt's branch action.
ui-timeline-branch-description = Ανοίγει έναν κλάδο συνεδρίας σε νέα καρτέλα, κρατώντας τη συνομιλία μέχρι αυτήν την εντολή

# Shown when a Session branch didn't open, before the reason.
ui-timeline-branch-failed = Δεν ήταν δυνατή η διακλάδωση από εδώ

# Asks again for a Session branch that didn't open. Keep it short.
ui-timeline-try-again = Επανάληψη

# The tooltip and accessible name of a control that focuses the chat tab called $title.
ui-timeline-focus-tab = Μετάβαση στο { $title }
ui-timeline-open-in-tab = Άνοιγμα σε καρτέλα
ui-timeline-open-file-in-tab = Άνοιγμα του { $path } σε καρτέλα

# What a Question the user left unanswered says in an answered-questions panel.
ui-timeline-no-answer = Καμία απάντηση

# A picture placeholder's reason when the file is gone.
ui-timeline-picture-no-file = Δεν υπάρχει τέτοιο αρχείο.

# A picture placeholder's reason when the picture is past the size caps.
ui-timeline-picture-too-large = Είναι πολύ μεγάλη για προεπισκόπηση.

# A picture placeholder's reason when the file doesn't decode.
ui-timeline-picture-unreadable = Δεν ήταν δυνατή η ανάγνωσή της ως εικόνας.

# A picture placeholder's reason when what came back was a link, not a picture.
ui-timeline-picture-not-a-picture = Δεν είναι εικόνα.

# A shell call's whole line while it runs: "Running git status". $target is the command's name.
ui-timeline-shell-running = Εκτέλεση { $target }

# A shell call's whole line once done: "Ran git status". $target is the command's name.
ui-timeline-shell-ran = Εκτελέστηκε { $target }

# A shell call's whole line while it runs, when its command can't be summed up.
ui-timeline-shell-running-a-command = Εκτέλεση εντολής

# A shell call's whole line once done, when its command can't be summed up.
ui-timeline-shell-ran-a-command = Εκτελέστηκε εντολή

## Timeline: how the Session's tool calls, file tiles and sub-agent cards draw.

# Hover tip on an opened image read's picture preview; says what a click does.
ui-timeline-draw-open-picture = Άνοιγμα στο πρόγραμμα προβολής εικόνων

# Small label over a sub-agent card's result when the sub-agent's call was refused; also over a tool line's refused result. Keep it to one word.
ui-timeline-draw-refused = Απορρίφθηκε

# Small label over a sub-agent card's result when the call succeeded. Keep it to one word.
ui-timeline-draw-result = Αποτέλεσμα

# Small label on a tool line whose call the user stopped. Keep it to one word.
ui-timeline-draw-stopped = Διακόπηκε

# Tooltip of the chevron button on a file card that folds the first lines of the file away.
ui-timeline-draw-hide-first-lines = Απόκρυψη πρώτων γραμμών

# Tooltip of the chevron button on a file card that unfolds the first lines of the file.
ui-timeline-draw-show-first-lines = Εμφάνιση πρώτων γραμμών

# Label of the quiet button on an opened Markdown file's card while the source shows; it switches to the formatted view. Keep it short.
ui-timeline-draw-formatted = Μορφοποιημένο

# Tooltip of the "Formatted" button.
ui-timeline-draw-show-formatted = Εμφάνιση με μορφοποίηση

# Label of the quiet button on an opened Markdown file's card while the formatted view shows; it switches to the source. Keep it short.
ui-timeline-draw-source = Πηγή

# Tooltip of the "Source" button.
ui-timeline-draw-show-source = Εμφάνιση της πηγής

# Muted note under a file card's first lines, saying the card shows only the start of the file.
ui-timeline-draw-showing-start = Εμφανίζεται η αρχή. Ανοίξτε το αρχείο για να το διαβάσετε ολόκληρο.

## Dictation: the microphone button, its status line and the speech-model download. Model picker: the composer's model chooser.

# Composer status line, before the first speech-model download. { $size } is the model's size, such as "503 MB".
ui-dictation-download-question = Να γίνει λήψη του μοντέλου ομιλίας ({ $size }); Μένει σε αυτό το μηχάνημα.

# The speech model's name in Settings. A product name; keep it as it is.
# Same as English.
ui-dictation-model-cohere = Cohere Transcribe 2 Nano

# The line under that name: every language the model hears.
ui-dictation-model-cohere-about = Αραβικά, Κινεζικά, Ολλανδικά, Αγγλικά, Γαλλικά, Γερμανικά, Ελληνικά, Ιταλικά, Ιαπωνικά, Κορεατικά, Πολωνικά, Πορτογαλικά, Ισπανικά και Βιετναμικά.

# The other speech model's name in Settings. "Whisper" is a product name.
# Same as English.
ui-dictation-model-whisper = Whisper base

# The line under that name.
ui-dictation-model-whisper-about = Μόνο Αγγλικά.

# Status line while a recording is transcribed.
ui-dictation-transcribing = Μεταγραφή…

# Status line while the microphone starts.
ui-dictation-starting = Εκκίνηση του μικροφώνου…

# Tooltip of the microphone button when another composer is dictating.
ui-dictation-tip-in-use = Η υπαγόρευση χρησιμοποιείται σε άλλο πεδίο σύνθεσης

# Tooltip of the microphone button while recording. Enter is a key name.
ui-dictation-tip-finish = Τέλος υπαγόρευσης (Enter)

# Tooltip of the microphone button while the microphone starts. Esc is a key name.
ui-dictation-tip-stop = Διακοπή του μικροφώνου (Esc)

# Tooltip of the microphone button when idle.
ui-dictation-tip-dictate = Υπαγόρευση

# Button in the status line that dismisses the download question; keep it short.
ui-dictation-not-now = Όχι τώρα

# Button in the status line that starts the speech-model download; keep it short.
ui-dictation-download = Λήψη

# Status line while this composer downloads the speech model.
ui-dictation-downloading = Λήψη του μοντέλου ομιλίας…

# Same, with progress. $progress is like "12 of 78 MB".
ui-dictation-downloading-progress = Λήψη του μοντέλου ομιλίας… { $progress }

# Status line while another composer downloads the speech model.
ui-dictation-downloading-elsewhere = Εκτελείται άλλη λήψη του μοντέλου ομιλίας…

# Same, with progress. $progress is like "12 of 78 MB".
ui-dictation-downloading-elsewhere-progress = Εκτελείται άλλη λήψη του μοντέλου ομιλίας… { $progress }

# Button that stops the speech-model download; keep it short.
ui-dictation-cancel = Άκυρο

# Status line while recording; the elapsed time follows it.
ui-dictation-listening = Ακρόαση

# Hint beside the recording time. Enter and Esc are key names.
ui-dictation-listening-keys = Enter τελειώνει · Esc ακυρώνει

# Tooltip of the button that closes a dictation error.
ui-dictation-close = Κλείσιμο

# Download progress in megabytes. $downloaded and $total are whole numbers.
ui-dictation-progress = { $downloaded } από { $total } MB

# A size in megabytes. $megabytes is a whole number.
# Same as English.
ui-dictation-size = { $megabytes } MB

# Model picker: placeholder of the search field.
ui-model-picker-search = Αναζήτηση μοντέλων

# Model picker: tooltip of the Favorites tab in the rail.
ui-model-picker-favorites = Αγαπημένα

# Model picker: heading of the thinking-levels column.
ui-model-picker-thinking = Σκέψη

# Model picker: tag on a model's default thinking level; keep it short.
ui-model-picker-default = Προεπιλογή

# Model picker: title of the empty Favorites tab.
ui-model-picker-no-favorites = Κανένα αγαπημένο ακόμα

# Model picker: the line under the empty Favorites title.
ui-model-picker-no-favorites-line = Βάλτε αστέρι σε ένα μοντέλο για να μείνει εδώ.

# Model picker: shown in the levels column for a model without thinking levels.
ui-model-picker-no-levels = Αυτό το μοντέλο δεν έχει επίπεδα σκέψης.

# Model picker footer: the normal-speed segment; keep it short.
ui-model-picker-standard = Κανονική

# Model picker footer: the fast-mode segment; keep it short.
ui-model-picker-fast = Γρήγορη

# Model picker: tooltip of an unstarred model's star.
ui-model-picker-star = Προσθήκη στα αγαπημένα

# Model picker: tooltip of a starred model's star.
ui-model-picker-unstar = Αφαίρεση από τα αγαπημένα

# Model picker: a Harness tab with no models yet. $harness is the Harness name.
ui-model-picker-no-models = Τα μοντέλα του { $harness } εμφανίζονται μόλις ξεκινήσει

# Model picker: the list when the search matches nothing. $query is what the user typed.
ui-model-picker-no-match = Κανένα μοντέλο δεν ταιριάζει με «{ $query }»

## Shared parts: Markdown chrome (charts, pictures, tables, code), command boxes, dialogs, composer frame

# Under a chart block whose JSON could not be drawn.
ui-markdown-chart-undrawn = Δεν ήταν δυνατή η σχεδίαση αυτού του γραφήματος.

# Chart toolbar button that switches to the numbers as a table; keep it short.
ui-markdown-chart-view-data = Δεδομένα

# Tooltip of the "View data" button.
ui-markdown-chart-view-data-tip = Εμφάνιση των αριθμών ως πίνακα

# Chart toolbar button, shown while the table is open, that goes back to the chart; keep it short.
ui-markdown-chart-view-chart = Γράφημα

# Tooltip of the "View chart" button.
ui-markdown-chart-view-chart-tip = Εμφάνιση του γραφήματος ξανά

# Tooltip of the chart's copy button: copies the chart's numbers.
ui-markdown-chart-copy-data = Αντιγραφή των δεδομένων

# Tooltip of the chart's copy button right after it copied.
ui-markdown-chart-copied = Αντιγράφηκε

# Button on a picture placeholder that loads a picture from the web; keep it short.
ui-markdown-picture-load-image = Φόρτωση εικόνας

# Placeholder text while a picture is on its way.
ui-markdown-picture-loading = Φόρτωση…

# Tooltip of the play button over a video preview: opens the video in the user's player.
ui-markdown-picture-play = Αναπαραγωγή στο πρόγραμμα αναπαραγωγής βίντεο

# Tooltip of a picture preview: opens the file in the user's image viewer.
ui-markdown-picture-open = Άνοιγμα στο πρόγραμμα προβολής εικόνων

# Placeholder reason when the app draws no pictures from the web or files.
ui-markdown-media-not-shown = Οι εικόνες δεν εμφανίζονται ακόμα εδώ.

# Tooltip of a table's copy button right after it copied.
ui-markdown-table-copied = Αντιγράφηκε

# Tooltip of a table's copy button: copies the table as Markdown.
ui-markdown-table-copy = Αντιγραφή πίνακα

# Label and tooltip of a code block's copy button right after it copied; keep it short.
ui-markdown-code-copied = Αντιγράφηκε

# Tooltip of a code block's copy button.
ui-markdown-code-copy = Αντιγραφή κώδικα

# Tooltip of the copy icon inside a box that holds a terminal command.
ui-commands-copy-command = Αντιγραφή εντολής

# Tooltip of the copy icon inside a box that holds a short code, such as a one-time sign-in code.
ui-commands-copy-code = Αντιγραφή κωδικού

# Italic note under a warning when a question was left without an answer.
ui-parts-no-answer = Καμία απάντηση

# Tooltip of a dialog's close button.
ui-dialog-close = Κλείσιμο

# Hint the composer frame shows while files are dragged over it.
ui-composer-drop = Αφήστε για επισύναψη

# Text of a dialog's Cancel button. Keep it short.
ui-dialog-cancel = Άκυρο

# A Connector's setting: the agent uses it. Keep it short.
ui-setting-allowed = Επιτρέπεται

# A Connector's setting: every call asks first. Keep it short.
ui-setting-ask-first = Ερώτηση πρώτα

# A Connector's setting: the agent doesn't get it. Keep it short.
ui-setting-off = Ανενεργό

# The Sandboxed Access level's name. Keep it short.
ui-access-sandboxed = Σε sandbox

# The Folder access Access level's name. Keep it short.
ui-access-folder-access = Πρόσβαση σε φάκελο

# The Home access Access level's name. Keep it short.
ui-access-home-access = Πρόσβαση στον αρχικό φάκελο

# The Full access Access level's name. Keep it short.
ui-access-full-access = Πλήρης πρόσβαση

# The Browser control Grant's name. Keep it short.
ui-grant-browser-control = Έλεγχος προγράμματος περιήγησης

# The Computer use Grant's name. Keep it short.
ui-grant-computer-use = Χρήση υπολογιστή

# A thinking level's name: Low. Keep it short.
ui-thinking-low = Χαμηλό

# A thinking level's name: Medium. Keep it short.
ui-thinking-medium = Μεσαίο

# A thinking level's name: High. Keep it short.
ui-thinking-high = Υψηλό

# A thinking level's name: Extra high. Keep it short.
ui-thinking-extra-high = Πολύ υψηλό

# A thinking level's name: Max. Keep it short.
ui-thinking-max = Μέγιστο

## About's trade mark row.

# The row's label in About. Keep it short.
ui-trade-mark-label = Εμπορικό σήμα

# The row's value. $number is the mark's number in the EU register, $owner its owner's name. Name the EU, and never use the ® symbol.
ui-trade-mark-notice = Το Ensemblr είναι καταχωρισμένο σήμα της Ευρωπαϊκής Ένωσης (αρ. { $number }). Δικαιούχος: { $owner }.

# Why signing in to Claude Code failed. `claude auth login` is a command: keep it as it is.
# Its program, $program, is in none of the $directories directories searched.
ui-claude-sign-in-not-found = { $directories ->
    [one] Το { $program } δεν βρέθηκε σε { $directories } κατάλογο.
   *[other] Το { $program } δεν βρέθηκε σε { $directories } καταλόγους.
}
# Its program, the file $program, couldn't be started. $detail is the system's own message.
ui-claude-sign-in-not-launched = Δεν ήταν δυνατή η εκτέλεση του { $program }: { $detail }
# It ended with an exit code, having printed $said last.
ui-claude-sign-in-exited-saying = Η σύνδεση δεν ολοκληρώθηκε. Δοκιμάστε ξανά. (claude auth login, κωδικός εξόδου { $code }: { $said })
# It ended with an exit code and printed nothing.
ui-claude-sign-in-exited = Η σύνδεση δεν ολοκληρώθηκε. Δοκιμάστε ξανά. (claude auth login, κωδικός εξόδου { $code })
# It was stopped, having printed $said last.
ui-claude-sign-in-stopped-saying = Η σύνδεση δεν ολοκληρώθηκε. Δοκιμάστε ξανά. (claude auth login διακόπηκε: { $said })
# It was stopped and had printed nothing.
ui-claude-sign-in-stopped = Η σύνδεση δεν ολοκληρώθηκε. Δοκιμάστε ξανά. (claude auth login διακόπηκε)
# Nobody finished in the browser in time.
ui-claude-sign-in-timed-out = { $minutes ->
    [one] Κανείς δεν ολοκλήρωσε τη σύνδεση μέσα σε { $minutes } λεπτό, γι' αυτό η αναμονή σταμάτησε.
   *[other] Κανείς δεν ολοκλήρωσε τη σύνδεση μέσα σε { $minutes } λεπτά, γι' αυτό η αναμονή σταμάτησε.
}
# Ensemblr can't tell how it ended. $detail is the system's own message.
ui-claude-sign-in-lost-track = Η κατάσταση της σύνδεσης δεν είναι πια γνωστή: { $detail }
