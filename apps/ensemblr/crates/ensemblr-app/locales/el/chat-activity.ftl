## The activity strip above the composer: the goal, the background work and the two popovers they open.

# The background trigger when the Harness lost contact and its tasks are unknown.
chat-activity-status-unknown = Άγνωστη κατάσταση

# Why the trigger says [`STATUS_UNKNOWN`].
chat-activity-stale-tip = Το Ensemblr έχασε την επαφή με το Harness. Ό,τι εμφανίζεται είναι η τελευταία αναφορά του· η επόμενη αναφορά την αντικαθιστά.

# The lost-contact banner over the popover's list.
chat-activity-stale-banner = Τελευταία αναφορά. Το Ensemblr έχασε την επαφή με το Harness· η επόμενη αναφορά αντικαθιστά αυτές τις γραμμές.

# The lost-contact banner at one line; [`STALE_BANNER`] is its tooltip.
chat-activity-stale-banner-short = Τελευταία αναφορά. Χάθηκε η επικοινωνία με το Harness.

# The goal trigger's tooltip.
chat-activity-goal-tip = Εμφάνιση του στόχου

# The goal trigger's tooltip while the status is the last one reported.
chat-activity-goal-stale-tip = Εμφάνιση του στόχου. Το Harness δεν έχει επιβεβαιώσει αυτή την κατάσταση από τότε που χάθηκε η επαφή.

# The goal popover's title.
chat-activity-goal = Στόχος
# The trigger's line while a goal is set. $objective is the goal, on one line.
chat-activity-goal-line = Στόχος: { $objective }

# The background popover's title.
chat-activity-background = Εργασία παρασκηνίου
# The trigger's line while background work runs. $count is how many.
chat-activity-background-count = Εργασία παρασκηνίου · { $count }

# The background trigger's label when nothing runs but its popover is still open for the last output.
chat-activity-none-running = Καμία σε εκτέλεση

# The goal trigger's label where no goal shows: the Harness may or may not have one, so it names no state.
chat-activity-goal-trigger = Στόχος

# The popover when no task runs and none is on show.
chat-activity-no-tasks = Τίποτα δεν εκτελείται στο παρασκήνιο.

# The detail of a sub-agent: where its work is. A Claude Code Subagent has no chat of its own; its messages sit in this conversation under the call that launched it.
chat-activity-subagent-output = Η εργασία του εμφανίζεται σε αυτή τη συνομιλία, κάτω από την κλήση του.

# The detail of a sub-agent beside its Show in conversation button, which already says where.
chat-activity-subagent-output-shown = Η εργασία του εμφανίζεται κάτω από την κλήση του.

# Scrolls the conversation to the call that launched a sub-agent.
chat-activity-show-in-conversation = Εμφάνιση στη συνομιλία

# [`SHOW_IN_CONVERSATION`]'s tooltip.
chat-activity-show-in-conversation-tip = Κλείστε αυτό και μετακινήστε τη συνομιλία στην κλήση που ξεκίνησε τον υποπράκτορα

# The expanded output's collapser.
chat-activity-show-fewer-lines = Εμφάνιση λιγότερων γραμμών

# What a goal status means, for its tooltip. Case: GoalStatus::Active
chat-activity-goal-status-tip-the-harness-works-toward = Το Harness εργάζεται για τον στόχο.

# What a goal status means, for its tooltip. Case: GoalStatus::Paused
chat-activity-goal-status-tip-the-goal-is-paused = Ο στόχος είναι σε παύση. Συνεχίστε τον για να προχωρήσει.

# What a goal status means, for its tooltip. Case: GoalStatus::Blocked
chat-activity-goal-status-tip-the-harness-can-t = Το Harness δεν μπορεί να προχωρήσει προς τον στόχο.

# What a goal status means, for its tooltip. Case: GoalStatus::UsageLimited
chat-activity-goal-status-tip-the-goal-stopped-on = Ο στόχος σταμάτησε στο όριο χρήσης του Harness.

# What a goal status means, for its tooltip. Case: GoalStatus::BudgetLimited
chat-activity-goal-status-tip-the-goal-stopped-on-2 = Ο στόχος σταμάτησε επειδή εξαντλήθηκε ο προϋπολογισμός διακριτικών.

# What a goal status means, for its tooltip. Case: GoalStatus::Complete
chat-activity-goal-status-tip-the-harness-reports-the = Το Harness αναφέρει ότι ο στόχος επιτεύχθηκε.

# What a goal status means, for its tooltip. Case: GoalStatus::Other(_)
chat-activity-goal-status-tip-the-status-the-harness = Η κατάσταση που ανέφερε το Harness.

# The goal's labels in its popover.
chat-activity-objective = Αντικείμενο

# The status row's label.
chat-activity-status = Κατάσταση

# The usage row's label.
chat-activity-usage = Χρήση

# The last reason's label.
chat-activity-last-reason = Τελευταίος λόγος

# The goal's actions.
chat-activity-edit = Επεξεργασία

# Clear the goal.
chat-activity-clear = Διαγραφή

# Pause the goal.
chat-activity-pause = Παύση

# Resume the goal.
chat-activity-resume = Συνέχιση

# Open the editor with no goal set.
chat-activity-set-goal = Ορισμός στόχου

# The Edit button's tooltip.
chat-activity-edit-tip = Αλλαγή του αντικειμένου

# The Clear button's tooltip.
chat-activity-clear-tip = Αφαίρεση του στόχου. Το Harness σταματά να εργάζεται για αυτόν.

# The Pause button's tooltip.
chat-activity-pause-tip = Παύση του στόχου μέχρι να τον συνεχίσετε

# The Resume button's tooltip.
chat-activity-resume-tip = Συνέχιση της εργασίας για τον στόχο

# Why a goal action is off: the Harness has no goal of its own.
chat-activity-no-goal-support = Αυτό το Harness δεν έχει στόχο που να αλλάζει από εδώ.

# Why a goal action is off: a change is on its way.
chat-activity-goal-pending = Μια αλλαγή στόχου είναι σε εξέλιξη.

# The goal popover with no goal.
chat-activity-no-goal = Χωρίς στόχο

# The goal popover on a Harness that never reports a goal.
chat-activity-no-goal-unknown = Το Ensemblr δεν μπορεί να πει αν έχει οριστεί στόχος. Η Διαγραφή στόχου αφαιρεί οποιονδήποτε στόχο έχει οριστεί για αυτή τη συνομιλία.

# The label of Clear where the goal can't be seen: it names what it clears.
chat-activity-clear-goal = Διαγραφή στόχου

# Clear's tooltip where the goal can't be seen: it still sends the clear.
chat-activity-clear-unknown-tip = Το Ensemblr δεν μπορεί να πει αν έχει οριστεί στόχος. Αυτό στέλνει τη διαγραφή ούτως ή άλλως.

# The Set goal button's tooltip.
chat-activity-set-goal-tip = Δώστε στον πράκτορα έναν στόχο για τον οποίο θα εργαστεί

# The editor's title over a goal that exists.
chat-activity-edit-title = Επεξεργασία στόχου

# The Save button's tooltip.
chat-activity-save-tip = Ορισμός ως στόχου

# The goal editor.
chat-activity-editor-objective-placeholder = Για ποιον στόχο να εργαστεί ο πράκτορας;

# The budget field's label.
chat-activity-budget = Προϋπολογισμός διακριτικών

# The budget field's placeholder.
chat-activity-budget-placeholder = Χωρίς όριο

# The budget field's unit, after its digits.
chat-activity-tokens-unit = διακριτικά

# Save the goal.
chat-activity-save = Αποθήκευση στόχου

# Back out of the editor.
chat-activity-cancel = Άκυρο

# The empty-objective message.
chat-activity-objective-required = Εισαγάγετε ένα αντικείμενο.

# The not-a-number message.
chat-activity-budget-invalid = Εισαγάγετε έναν ακέραιο αριθμό διακριτικών ή αφήστε το κενό.

# A task's state, as a word. Case: BackgroundStatus::Running
chat-activity-state-running = Εκτελείται

# A task's state, as a word. Case: BackgroundStatus::Paused
chat-activity-state-paused = Παύση

# A task's state, as a word. Case: BackgroundStatus::Stopping
chat-activity-state-stopping = Διακοπή…

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Running
chat-activity-state-stale-last-seen-running = Τελευταία φορά εκτελούνταν

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Paused
chat-activity-state-stale-last-seen-paused = Τελευταία φορά ήταν σε παύση

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Stopping
chat-activity-state-stale-last-seen-stopping = Τελευταία φορά διακοπτόταν

# No output has arrived.
chat-activity-no-output = Δεν υπάρχει έξοδος ακόμη.

# The task has no output to read.
chat-activity-no-output-kind = Αυτό το είδος εργασίας δεν έχει έξοδο για εμφάνιση.

# The tail is loading for the first time.
chat-activity-loading-output = Ανάγνωση της εξόδου…

# The Harness can't read output.
chat-activity-no-read = Αυτό το Harness δεν μπορεί να εμφανίσει την έξοδο μιας εργασίας.

# Nothing is selected.
chat-activity-select-a-task = Επιλέξτε μια εργασία για να δείτε την έξοδό της.

# Opens a task's output tail.
chat-activity-show-output = Εμφάνιση εξόδου

# The Copy button.
chat-activity-copy = Αντιγραφή

# The Copy button's tooltip.
chat-activity-copy-tip = Αντιγραφή της εξόδου που εμφανίζεται

# The Copy button while earlier output was discarded: it copies the retained tail only.
chat-activity-copy-tail = Αντιγραφή τέλους

# Why Copy is off.
chat-activity-copy-off = Δεν υπάρχει ακόμη έξοδος για αντιγραφή.

# Why a stop or a goal change is off: Ensemblr lost contact with the Harness.
chat-activity-stale-off = Χάθηκε η επικοινωνία με το Harness, γι' αυτό δεν μπορεί να σταλεί τίποτα μέχρι να επανέλθει.

# The footer's short reason while contact is lost: Stop is off.
chat-activity-stale-stop-note = Η Διακοπή χρειάζεται επικοινωνία με το Harness

# Why Stop is off: the task already ended.
chat-activity-task-ended = Αυτή η εργασία έχει τελειώσει.

# The Stop button.
chat-activity-stop = Διακοπή

# The Stop button, while the stop is on its way.
chat-activity-stopping = Διακοπή…

# Why Stop is off: the Harness stops no single task.
chat-activity-no-stop-support = Αυτό το Harness δεν μπορεί να διακόψει μία μεμονωμένη εργασία.

# Why Stop is off: the task has no stop of its own.
chat-activity-no-stop-task = Αυτή η εργασία δεν έχει δική της διακοπή. Τελειώνει με το έργο της ή με τη συνεδρία.

# Why Stop is off: a sub-agent ends with its turn.
chat-activity-no-stop-subagent = Ένας υποπράκτορας δεν έχει δική του διακοπή. Τελειώνει όταν τελειώσει ο γύρος του.

# Why Stop is off: it already runs.
chat-activity-stop-pending = Η διακοπή είναι σε εξέλιξη.

# The Harness declined the stop.
chat-activity-stop-refused = Το Harness αρνήθηκε να διακόψει αυτή την εργασία.

# The stop's reply never came.
chat-activity-stop-unknown = Η διακοπή στάλθηκε αλλά το αποτέλεσμα είναι άγνωστο. Η επόμενη ενημέρωση θα το ξεκαθαρίσει.

# A running task's name in a counted list; the trigger joins these with a dot. $count is how many.
chat-activity-count-running = { $count } σε εκτέλεση
chat-activity-count-stopping = { $count } σε διακοπή
chat-activity-count-paused = { $count } σε παύση
# The background trigger's label after contact was lost. $what is what the strip last counted.
chat-activity-last-seen = Τελευταία φορά: { $what }
# The compact goal trigger's tooltip. $status is the goal's status, $objective its objective.
chat-activity-goal-compact-tip = Εμφάνιση του στόχου. { $status }: { $objective }
# The compact background trigger's label. $count is how many tasks.
chat-activity-tasks = { $count ->
    [one] { $count } εργασία
   *[other] { $count } εργασίες
}
# The background trigger's tooltip when nothing runs.
chat-activity-background-tip-none = Εμφάνιση της τελευταίας εργασίας παρασκηνίου
# The background trigger's tooltip. $count is how many tasks.
chat-activity-background-tip = { $count ->
    [one] Εμφάνιση της { $count } εργασίας στο παρασκήνιο
   *[other] Εμφάνιση των { $count } εργασιών στο παρασκήνιο
}
# The accessible name of the Stop button of a task. $name is the task.
chat-activity-stop-name = Διακοπή του { $name }
# A long command output's expander. $count is how many lines it adds.
chat-activity-show-more-lines = { $count ->
    [one] Εμφάνιση { $count } ακόμη γραμμής
   *[other] Εμφάνιση { $count } ακόμη γραμμών
}
# A goal's status as the Harness reports it.
chat-activity-goal-active = Ενεργός
chat-activity-goal-paused = Παύση
chat-activity-goal-blocked = Αποκλεισμένος
chat-activity-goal-usage-limited = Όριο χρήσης
chat-activity-goal-budget-limited = Ο προϋπολογισμός εξαντλήθηκε
chat-activity-goal-complete = Ολοκληρώθηκε
# Usage of a goal: Claude's iterations.
chat-activity-iterations = { $count ->
    [one] { $count } επανάληψη
   *[other] { $count } επαναλήψεις
}
# Usage of a goal: Codex's tokens. $used is a compact count such as 1.2k.
chat-activity-tokens = { $used } διακριτικά
# Usage of a goal: tokens against the budget. $used and $budget are compact counts.
chat-activity-tokens-of = { $used } από { $budget } διακριτικά
# A count in thousands. $number is such as 1.2 or 10; keep the suffix short.
# Same as English.
chat-activity-compact-thousands = { $number }k
# A count in millions. $number is such as 3.4; keep the suffix short.
# Same as English.
chat-activity-compact-millions = { $number }M
# A duration of whole seconds; keep it short.
chat-activity-elapsed-seconds = { $seconds }δ
# A duration of whole minutes; keep it short.
chat-activity-elapsed-minutes = { $minutes }λ
# A duration of whole hours; keep it short.
chat-activity-elapsed-hours = { $hours }ω
# A duration of hours and minutes; keep it short.
chat-activity-elapsed-hours-minutes = { $hours }ω { $minutes }λ
# A kind of background work, as a word.
chat-activity-kind-subagent = Υποπράκτορας
chat-activity-kind-shell = Κέλυφος
chat-activity-kind-monitor = Παρακολούθηση
chat-activity-kind-workflow = Ροή εργασιών
chat-activity-kind-mcp-task = Εργασία MCP
# The tool a task ran last. $tool is the tool's name.
chat-activity-last-tool = Τελευταίο εργαλείο: { $tool }
# The note that a task's output tail was cut. $shown and $total are sizes such as 8 KB.
chat-activity-cut = Εμφάνιση των τελευταίων { $shown } από { $total }.
# The same note when the harness didn't say how much output there was.
chat-activity-cut-unknown = Εμφάνιση μόνο του τέλους της εξόδου.
# A size in bytes.
# Same as English.
chat-activity-bytes = { $count } B
# A size in kilobytes. $number is such as 8 or 2.4.
# Same as English.
chat-activity-kilobytes = { $number } KB
# A size in megabytes. $number is such as 2.4.
# Same as English.
chat-activity-megabytes = { $number } MB
# The Copy button's tooltip while earlier output was discarded. $kept is the note on the cut, such as "Showing the last 8 KB of 3 MB".
chat-activity-copy-tail-tip = Αντιγραφή της εξόδου που εμφανίζεται. { $kept }· η προηγούμενη έξοδος έχει χαθεί.
# A stale row's age: how long ago the task started. $elapsed is such as 4m.
chat-activity-started-ago = Ξεκίνησε πριν από { $elapsed }
# The Stop button's tooltip for a task. $name is the task.
chat-activity-stop-tip = Διακοπή του «{ $name }». Ο γύρος και οι υπόλοιπες εργασίες συνεχίζουν.
# A failure of a request from the strip: the Harness can't do it.
chat-activity-failure-unsupported = Αυτό το Harness δεν το υποστηρίζει.
# A failure of a request from the strip: no Session is running.
chat-activity-failure-not-running = Η συνεδρία δεν εκτελείται, γι' αυτό δεν υπάρχει τίποτα να ζητηθεί.
# The popover's key hints, joined with dots; keep each short.
chat-activity-key-select = ↑↓ επιλογή
chat-activity-key-show-output = ↵ εμφάνιση εξόδου
chat-activity-key-stop = ⌫ διακοπή
chat-activity-key-close = Esc κλείσιμο
