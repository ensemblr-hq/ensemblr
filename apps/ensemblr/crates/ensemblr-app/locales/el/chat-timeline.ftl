## The timeline's rows, cards, notices and every failure's sentence and next step.

# A thinking block still being written.
chat-timeline-thinking = Σκέψη

# The working row, while the turn writes its answer.
chat-timeline-writing = Γράφει

# The working row, while a call's input is being written.
chat-timeline-preparing = Προετοιμασία κλήσης εργαλείου

# The working row, while a call of its kind runs.
chat-timeline-running-command = Εκτελεί εντολή

# See [`RUNNING_COMMAND`].
chat-timeline-reading = Διαβάζει

# See [`RUNNING_COMMAND`].
chat-timeline-editing = Επεξεργάζεται

# See [`RUNNING_COMMAND`].
chat-timeline-searching = Αναζητά

# See [`RUNNING_COMMAND`].
chat-timeline-on-the-web = Αναζητά στο διαδίκτυο

# See [`RUNNING_COMMAND`].
chat-timeline-subagent-at-work = Ένας υποπράκτορας εργάζεται

# The working row, when nothing says more.
chat-timeline-working = Εργάζεται

# A prompt's menu item and button.
chat-timeline-branch = Δημιουργία κλάδου από εδώ

# The right click menu's items.
chat-timeline-copy = Αντιγραφή

chat-timeline-select-all = Επιλογή όλων

# Under a prompt sent into a running turn.
chat-timeline-steered = Στάλθηκε ενώ εργαζόταν ο πράκτορας

# An open Subagent card with nothing to show yet.
chat-timeline-nothing-yet = Δεν υπάρχει αποτέλεσμα ακόμη.

# An open Subagent card that was stopped before it reported.
chat-timeline-stopped-early = Διακόπηκε πριν αναφέρει οτιδήποτε.

# Questions that wait.
chat-timeline-waiting-answer = Αναμονή για την απάντησή σας

# A permission request the Harness withdrew.
chat-timeline-withdrawn = Ανακλήθηκε

# A Question left unanswered.
chat-timeline-no-answer = Καμία απάντηση

# An interrupted turn, as a notice.
chat-timeline-you-stopped = Διακόψατε τον γύρο

# The timeline, to a screen reader.
chat-timeline-timeline = Χρονολόγιο

# How the user answered a permission request. Case: ApprovalAnswer::Allow
chat-timeline-answered-allowed = Επιτράπηκε

# How the user answered a permission request. Case: ApprovalAnswer::AllowForSession
chat-timeline-answered-allowed-for-this-session = Επιτράπηκε για αυτή τη συνεδρία

# How the user answered a permission request. Case: ApprovalAnswer::Deny
chat-timeline-answered-denied = Απορρίφθηκε

# What a notice says. Case: SessionNotice::Compacted
chat-timeline-notice-context-compacted = Το περιβάλλον συμπιέστηκε

# What a notice says. Case: SessionNotice::SteerQueued
chat-timeline-notice-your-message-waits-in = Το μήνυμά σας περιμένει στην ουρά: ο γύρος δεν μπόρεσε να το δεχτεί

# What a notice says. Case: SessionNotice::PlanSubmitted
chat-timeline-notice-plan-submitted-for-your = Το σχέδιο υποβλήθηκε για αξιολόγησή σας

# What a notice says. Case: SessionNotice::CheckpointFailed
chat-timeline-notice-this-turn-has-no = Αυτός ο γύρος δεν έχει σημείο ελέγχου: δεν ήταν δυνατή η καταγραφή του

# What a notice says. Case: SessionNotice::CheckpointRestored
chat-timeline-notice-files-restored-to-an = Τα αρχεία επανήλθαν σε προηγούμενο σημείο ελέγχου

# What a notice says. Case: SessionNotice::LinkedDirectoriesApplied
chat-timeline-notice-linked-directories-updated = Οι συνδεδεμένοι κατάλογοι ενημερώθηκαν

# What a command's output is headed when the Harness names no command.
chat-timeline-command-output = Έξοδος εντολής

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, _, _, true)
chat-timeline-mode-change-switched-to-plan-mode = Αλλαγή σε Λειτουργία σχεδίου · AFK ανενεργό

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, ..)
chat-timeline-mode-change-switched-to-plan-mode-2 = Αλλαγή σε Λειτουργία σχεδίου

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, true, _)
chat-timeline-mode-change-switched-to-afk-plan = Αλλαγή σε AFK · Λειτουργία σχεδίου ανενεργή

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, ..)
chat-timeline-mode-change-switched-to-afk = Αλλαγή σε AFK

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, true, _)
chat-timeline-mode-change-plan-mode-off = Λειτουργία σχεδίου ανενεργή

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, true)
chat-timeline-mode-change-afk-off = AFK ανενεργό

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, false)
chat-timeline-mode-change-plan-mode-and-afk = Λειτουργία σχεδίου και AFK ανενεργά

# The Session's Harness by name, once its summary came. Case: agent.map_or
chat-timeline-agent-name-the-agent = Ο πράκτορας

# The Continue at reset switch's tooltip.
chat-timeline-continue-at-reset-tip = Στέλνει μόνο του Συνέχεια μισό λεπτό μετά την επαναφορά του ορίου. Αν στείλετε οτιδήποτε πρώτα, απενεργοποιείται.

# A recovery's button. Case: Recovery::Retry
chat-timeline-recovery-retry = Επανάληψη

# A recovery's button. Case: Recovery::EditPrompt
chat-timeline-recovery-edit-prompt = Επεξεργασία prompt

# A recovery's button. Case: Recovery::ChangePermissionMode
chat-timeline-recovery-change-permission-mode = Αλλαγή λειτουργίας δικαιωμάτων

# A recovery's button. Case: Recovery::SignIn
chat-timeline-recovery-sign-in = Σύνδεση

# A recovery's button. Case: Recovery::SwitchModel
chat-timeline-recovery-switch-model = Αλλαγή μοντέλου

# A recovery's button. Case: Recovery::NewSession
chat-timeline-recovery-new-session = Νέα συνεδρία

# A recovery's button. Case: Recovery::StatusPage
chat-timeline-recovery-open-status-page = Άνοιγμα σελίδας κατάστασης

# A recovery's button. Case: Recovery::OpenDiagnostics
chat-timeline-recovery-open-diagnostics = Άνοιγμα διαγνωστικών

# A recovery's button. Case: Recovery::OpenSetup
chat-timeline-recovery-open-setup = Άνοιγμα ρύθμισης

# A recovery's button. Case: Recovery::OpenConnectors
chat-timeline-recovery-open-connectors = Άνοιγμα Connectors

# A recovery's button. Case: Recovery::Restart
chat-timeline-recovery-restart = Επανεκκίνηση

# A recovery's button. Case: Recovery::TurnOffPlanMode
chat-timeline-recovery-turn-plan-mode-off = Απενεργοποίηση Λειτουργίας σχεδίου

# A recovery's button. Case: Recovery::TurnOffAfk
chat-timeline-recovery-turn-afk-off = Απενεργοποίηση AFK

# The Continue button's label while a Continue at reset is armed.
chat-timeline-continue-now = Συνέχεια τώρα

# The empty tab's second line, before the branch it works on.
chat-timeline-works-on = Εργάζεται στον κλάδο

# The empty tab when no Harness can take a message.
chat-timeline-no-agent = Κανένας πράκτορας δεν είναι έτοιμος: εγκαταστήστε έναν και συνδεθείτε.

# Why the user is asked. Case: AskReason::ApprovalRequired
chat-timeline-why-this-workspace-asks-before = Αυτός ο χώρος εργασίας ρωτά πριν ένα εργαλείο γράψει.

# Why the user is asked. Case: AskReason::OutsideWorkspace
chat-timeline-why-it-would-write-outside = Θα έγραφε εκτός του χώρου εργασίας.

# Why the user is asked. Case: AskReason::ConnectorAskFirst
chat-timeline-why-you-set-this-connector = Ορίσατε αυτό το Connector σε Ερώτηση πρώτα.

# The approval card's buttons.
chat-timeline-allow = Να επιτραπεί

chat-timeline-allow-for-session = Να επιτραπεί για αυτή τη συνεδρία

chat-timeline-deny = Άρνηση

# Under a Question that takes several options.
chat-timeline-pick-several = Επιλέξτε όσα θέλετε

# The field under the options.
chat-timeline-something-else = Κάτι άλλο…

# Opens the note.
chat-timeline-add-note = Σημείωση

# The question card's buttons.
chat-timeline-decline = Απόρριψη

chat-timeline-back = Πίσω

# The last step's tab.
chat-timeline-review = Αξιολόγηση

# After a first Esc.
chat-timeline-esc-again = Πατήστε ξανά Esc για απόρριψη

# The answers didn't reach the agent.
chat-timeline-not-sent = Δεν ήταν δυνατή η αποστολή των απαντήσεών σας. Δοκιμάστε ξανά.

# An approval's answer didn't reach the agent.
chat-timeline-approval-not-sent = Δεν ήταν δυνατή η αποστολή της απάντησής σας. Επιλέξτε ξανά.

# What the button that goes on says. Case: Next::Question
chat-timeline-next-next = Επόμενο

# What the button that goes on says. Case: Next::Review
chat-timeline-next-review = Αξιολόγηση

# What the button that goes on says. Case: Next::SendOne
chat-timeline-next-send-answer = Αποστολή απάντησης

# What the button that goes on says. Case: Next::SendAll
chat-timeline-next-send-answers = Αποστολή απαντήσεων

# What Enter does, in a key hint. Case: Next::Question
chat-timeline-enter-hint-next = επόμενο

# What Enter does, in a key hint. Case: Next::Review
chat-timeline-enter-hint-review = αξιολόγηση

# What Enter does, in a key hint. Case: Next::SendOne | Next::SendAll
chat-timeline-enter-hint-send = αποστολή

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-it-didn-t-say = Δεν είπε πότε γίνεται επαναφορά του ορίου. Ελέγξτε τη συνδρομή και τη χρέωση.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-check-the-plan-and = Ελέγξτε τη συνδρομή και τη χρέωση και μετά συνεχίστε.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-change-the-prompt-and = Αλλάξτε το prompt και στείλτε το ξανά.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-sends-the-prompt = Η Επανάληψη στέλνει ξανά το prompt.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-the-provider-says-why = Ο πάροχος εξηγεί γιατί στις Λεπτομέρειες. Δοκιμάστε ξανά όταν λυθεί.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-in-a-moment = Δοκιμάστε ξανά σε λίγο.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-switch-to-another-model = Αλλάξτε σε άλλο μοντέλο και δοκιμάστε ξανά.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-shorten-the-prompt-or = Συντομεύστε το prompt ή ξεκινήστε νέα συνεδρία.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-picks-up-where = Η Συνέχεια ξαναρχίζει από εκεί που σταμάτησε, ή επεξεργαστείτε το prompt.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-carries-on-or = Η Συνέχεια προχωρά, ή η Επανάληψη στέλνει ξανά το prompt.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-run-pi-in-a = Εκτελέστε το pi σε τερματικό, πληκτρολογήστε /login και δοκιμάστε ξανά.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-sign-in-then-retry = Συνδεθείτε και δοκιμάστε ξανά.

# The working row, while an MCP server's tool runs. $server is the server's name.
chat-timeline-using = Χρήση του { $server }
# Why a test run failed. $count is how many tests.
chat-timeline-tests-failed = { $count ->
    [one] { $count } δοκιμή απέτυχε
   *[other] { $count } δοκιμές απέτυχαν
}

# The head of a panel of Questions the user left unanswered. $total is how many.
chat-timeline-questions-left = { $total ->
    [one] Αφήσατε { $total } ερώτηση αναπάντητη
   *[other] Αφήσατε { $total } ερωτήσεις αναπάντητες
}
# The head of a panel of Questions the user answered.
chat-timeline-questions-answered = { $total ->
    [one] Απαντήσατε σε { $total } ερώτηση
   *[other] Απαντήσατε σε { $total } ερωτήσεις
}
# The head of a panel of Questions with some answered. $answered of $total.
chat-timeline-questions-answered-of = { $total ->
    [one] Απαντήσατε σε { $answered } από { $total } ερώτηση
   *[other] Απαντήσατε σε { $answered } από { $total } ερωτήσεις
}
# The head of a panel of Questions the user dismissed.
chat-timeline-questions-dismissed = { $total ->
    [one] Απορρίψατε { $total } ερώτηση
   *[other] Απορρίψατε { $total } ερωτήσεις
}
# The head of a panel of Questions the agent withdrew.
chat-timeline-questions-withdrawn = { $total ->
    [one] { $total } ερώτηση ανακλήθηκε
   *[other] { $total } ερωτήσεις ανακλήθηκαν
}

# A notice: compacting the conversation failed.
chat-timeline-compaction-failed = Η συμπίεση της συνομιλίας απέτυχε
# A notice: a Connector failed to start. $name is the Connector.
chat-timeline-connector-failed = Το Connector { $name } δεν ξεκίνησε
# A notice: a Connector needs a sign-in. $name is the Connector.
chat-timeline-connector-needs-sign-in = Το Connector { $name } χρειάζεται να συνδεθείτε
# A Harness warning's headline by where it came from.
chat-timeline-warning-hook = Ένα hook ανέφερε πρόβλημα
chat-timeline-warning-extension = Μια επέκταση ανέφερε πρόβλημα
chat-timeline-warning-config = Προειδοποίηση διαμόρφωσης
chat-timeline-warning-harness = Ο πράκτορας προειδοποίησε
# A Harness warning with a name. $what is the headline, $name what it names.
chat-timeline-warning-named = { $what }: { $name }

# The one notice for two or more Connectors that failed to start. $count is how many.
chat-timeline-connectors-failed = { $count } Connectors δεν ξεκίνησαν
# The one notice for two or more Connectors that need a sign-in. $count is how many.
chat-timeline-connectors-sign-in = { $count } Connectors χρειάζονται να συνδεθείτε
# The one notice for Connectors down for both reasons. $total are down, $sign_in need a sign-in, $failed failed to start.
chat-timeline-connectors-both = { $total } Connectors δεν λειτουργούν: { $sign_in } { $sign_in ->
    [one] χρειάζεται
   *[other] χρειάζονται
} να συνδεθείτε, { $failed } δεν ξεκίνησαν
# One Connector's line in the notice's Details. $name is the Connector.
chat-timeline-connector-line-sign-in = { $name } (χρειάζεται σύνδεση)
chat-timeline-connector-line-failed = { $name } (δεν ξεκίνησε)

# A goal notice. $objective is the goal.
chat-timeline-goal-set = Ορίστηκε στόχος: { $objective }
chat-timeline-goal-cleared = Ο στόχος διαγράφηκε
chat-timeline-goal-reached = Ο στόχος επιτεύχθηκε
chat-timeline-goal-paused = Ο στόχος τέθηκε σε παύση
chat-timeline-goal-resumed = Ο στόχος συνεχίστηκε

# What a kind of background work is called, lowercase, inside a sentence.
chat-timeline-kind-subagent = ο υποπράκτορας
chat-timeline-kind-shell = η εντολή κελύφους
chat-timeline-kind-monitor = η παρακολούθηση
chat-timeline-kind-workflow = η ροή εργασιών
chat-timeline-kind-mcp-task = η εργασία MCP
# A kind of background work the app doesn't know. $name is what the Harness called it.
chat-timeline-kind-other = η εργασία ({ $name })
# The line of background work that started, by kind.
chat-timeline-started-subagent = Ξεκίνησε ένας υποπράκτορας
chat-timeline-started-shell = Ξεκίνησε μια εντολή κελύφους
chat-timeline-started-monitor = Ξεκίνησε μια παρακολούθηση
chat-timeline-started-workflow = Ξεκίνησε μια ροή εργασιών
chat-timeline-started-mcp-task = Ξεκίνησε μια εργασία MCP
# The line of background work of an unknown kind that started. $name is what the Harness called it.
chat-timeline-started-other = Ξεκίνησε μια εργασία ({ $name })
# How a background task ended, lowercase, after its kind.
chat-timeline-outcome-completed = ολοκληρώθηκε
chat-timeline-outcome-stopped = διακόπηκε
chat-timeline-outcome-failed = απέτυχε
chat-timeline-outcome-replaced = αντικαταστάθηκε
# The line of background work that ended. $kind is its kind and $outcome how it ended, as words.
chat-timeline-background-ended = { $kind } { $outcome }

# A failed turn's sentence. $agent is the Session's Harness, or "The agent" when unknown.
chat-timeline-failure-rate-limit = { $agent }: συμπληρώθηκε το όριο συχνότητας αιτημάτων της συνδρομής.
chat-timeline-failure-billing = Ο λογαριασμός του παρόχου δεν μπορεί να πληρώσει αυτόν τον γύρο.
chat-timeline-failure-refusal = Το μοντέλο αρνήθηκε να απαντήσει.
# $status is the exit status of its process.
chat-timeline-failure-crash-status = { $agent }: σταμάτησε, η διεργασία του τερμάτισε με κατάσταση { $status }.
chat-timeline-failure-crash-killed = { $agent }: σταμάτησε, η διεργασία του τερματίστηκε βίαια.
chat-timeline-failure-disconnected = { $agent }: έχασε τη σύνδεσή του με τον πάροχο.
chat-timeline-failure-not-signed-in = { $agent }: δεν είναι συνδεδεμένο.
chat-timeline-failure-other = Ο γύρος απέτυχε.
chat-timeline-failure-account-blocked = { $agent }: ο πάροχος απέκλεισε αυτόν τον λογαριασμό.
chat-timeline-failure-provider-unavailable = { $agent }: ο πάροχος δεν είναι διαθέσιμος.
chat-timeline-failure-invalid-request = Ο πάροχος απέρριψε το αίτημα.
chat-timeline-failure-model-unavailable = Το μοντέλο δεν είναι διαθέσιμο σε αυτόν τον λογαριασμό.
chat-timeline-failure-context-full = Η συνομιλία δεν χωρά πια στο παράθυρο περιβάλλοντος του μοντέλου.

# The sentence for a turn that hit a limit.
chat-timeline-limit-output = Το μοντέλο έφτασε το όριο εξόδου για αυτόν τον γύρο.
chat-timeline-limit-turns = { $agent }: έφτασε το όριο γύρων.
chat-timeline-limit-spend = { $agent }: έφτασε το όριο δαπάνης για αυτόν τον γύρο.
chat-timeline-limit-attempts = { $agent }: εξαντλήθηκαν οι προσπάθειες.
# The sentence for a turn that was cancelled.
chat-timeline-cancelled-harness = { $agent }: ακύρωσε τον γύρο.
chat-timeline-cancelled-hook = Ένα hook διέκοψε τον γύρο.
# The second line of a rate-limit row whose reset has passed. $time is a clock time.
chat-timeline-reset-passed = Έγινε επαναφορά στις { $time }.

# A tool call the daemon refused without asking, and why. $tool is the tool.
chat-timeline-refused-read-only = Το { $tool } απορρίφθηκε: αυτός ο χώρος εργασίας είναι μόνο για ανάγνωση.
chat-timeline-refused-plan-mode = Το { $tool } απορρίφθηκε: η Λειτουργία σχεδίου ήταν ενεργή και μόνο διαβάζει.
chat-timeline-refused-unvouched = Το { $tool } απορρίφθηκε: το Ensemblr δεν μπορεί να εγγυηθεί για αυτό το εργαλείο.
chat-timeline-refused-afk = Το { $tool } απορρίφθηκε: το AFK ήταν ενεργό, γι' αυτό τίποτα δεν μπορούσε να περιμένει εσάς.
chat-timeline-refused-afk-history = Το { $tool } απορρίφθηκε: το AFK ήταν ενεργό και αυτό κάνει merge ή ξαναγράφει το ιστορικό.
chat-timeline-refused-compute-queue = Το { $tool } απορρίφθηκε: οι βαριές εντολές εκτελούνται μέσω της ουράς υπολογισμών.
chat-timeline-refused-harness-launch = Το { $tool } απορρίφθηκε: οι πράκτορες ξεκινούν άλλους πράκτορες ως συνεδρίες του Ensemblr.
chat-timeline-refused-linked-directory = Το { $tool } απορρίφθηκε: οι συνδεδεμένοι κατάλογοι είναι μόνο για ανάγνωση.
chat-timeline-refused-other-worktree = Το { $tool } απορρίφθηκε: ο πράκτορας ενός θυγατρικού worktree γράφει μόνο στο δικό του worktree.
chat-timeline-refused-not-planning = Το { $tool } απορρίφθηκε: η Λειτουργία σχεδίου είναι ανενεργή.
chat-timeline-refused-plan-enter = Το { $tool } απορρίφθηκε: τη Λειτουργία σχεδίου την ενεργοποιείτε μόνο εσείς.
chat-timeline-refused-descendant = Το { $tool } απορρίφθηκε: μόνο ο κύριος πράκτορας υποβάλλει σχέδια ή σας ρωτά.
chat-timeline-refused-unreachable = Το { $tool } απορρίφθηκε: το Ensemblr δεν μπόρεσε να το ελέγξει.
chat-timeline-refused-connector-off = Το { $tool } απορρίφθηκε: απενεργοποιήσατε το Connector του για αυτή τη συνεδρία.
chat-timeline-refused-unanswered = Το { $tool } απορρίφθηκε: κανείς δεν απάντησε εγκαίρως.

# The rule that refused a tool, as the Details of its row name it.
chat-timeline-rule-read-only = Λειτουργία δικαιωμάτων: Μόνο ανάγνωση
chat-timeline-rule-plan-mode = Η Λειτουργία σχεδίου ήταν ενεργή για αυτή τη συνεδρία
chat-timeline-rule-unvouched = Εργαλείο για το οποίο το Ensemblr δεν εγγυάται
chat-timeline-rule-afk = Το AFK ήταν ενεργό για αυτή τη συνεδρία
chat-timeline-rule-afk-history = Το AFK απορρίπτει τα merge και την αναδιάταξη ιστορικού
chat-timeline-rule-compute-queue = Οι βαριές εντολές περνούν από την ουρά υπολογισμών
chat-timeline-rule-harness-launch = Οι πράκτορες ξεκινούν άλλους πράκτορες ως συνεδρίες του Ensemblr
chat-timeline-rule-linked-directory = Οι συνδεδεμένοι κατάλογοι είναι μόνο για ανάγνωση
chat-timeline-rule-other-worktree = Ο πράκτορας ενός θυγατρικού worktree γράφει μόνο στο δικό του worktree
chat-timeline-rule-not-planning = Η Λειτουργία σχεδίου είναι ανενεργή: δεν μπορούν να υποβληθούν σχέδια
chat-timeline-rule-plan-enter = Τη Λειτουργία σχεδίου την ενεργοποιεί μόνο ο χρήστης
chat-timeline-rule-descendant = Μόνο ο κύριος πράκτορας υποβάλλει σχέδια ή ρωτά τον χρήστη
chat-timeline-rule-unreachable = Το daemon δεν μπόρεσε να ελέγξει την κλήση
chat-timeline-rule-connector-off = Το Connector του εργαλείου είναι ανενεργό για αυτή τη συνεδρία
chat-timeline-rule-unanswered = Η έγκριση έληξε
# The Details line naming that rule. $rule is one of the lines above.
chat-timeline-rule = Κανόνας: { $rule }

# The empty tab's first line. $agent is the Harness.
chat-timeline-new-chat = Νέα συνομιλία με { $agent }
# The approval card's title. $agent is the Harness, or "The agent". $tool is the tool.
chat-timeline-wants-to-use = { $agent } θέλει να χρησιμοποιήσει το { $tool }
# Which of the waiting requests or Questions shows, such as "1 of 3"; keep it short.
chat-timeline-position = { $index } από { $of }
# The question card's title with one Question. $agent is the Harness, or "The agent".
chat-timeline-has-a-question = { $agent } έχει μια ερώτηση
# The note field's placeholder. $agent is the Harness.
chat-timeline-note-for = Σημείωση για { $agent }…
# The note field's placeholder when no Harness is known.
chat-timeline-note-for-agent = Σημείωση για τον πράκτορα…
# A Question's step whose header is too long for a tab; keep it short. $number counts from 1.
chat-timeline-step-title = Ερώτηση { $number }
# The review's progress when every question is answered.
chat-timeline-all-answered = Όλες απαντήθηκαν
# The review's progress, such as "2 of 3 answered".
chat-timeline-answered-count = { $answered } από { $of } απαντήθηκαν
# The key hint under a Question: the keys that choose, such as "↑↓ 1-4". $max is the highest number key.
# Same as English.
chat-timeline-choose-keys = ↑↓ 1-{ $max }
# The key hint under a Question that takes several options: what the keys do.
chat-timeline-choose-toggle = εναλλαγή
# The key hint under a Question that takes one option: what the keys do.
chat-timeline-choose-choose = επιλογή

# A search call's target. $pattern is what it searched for, $path where.
chat-timeline-grep-in = { $pattern } σε { $path }
# The last line of a long tool input cut short. $count is how many lines are left out.
chat-timeline-input-more-lines = { $count ->
    [one] … ακόμη { $count } γραμμή
   *[other] … ακόμη { $count } γραμμές
}
# A call row's sentence when it failed without saying why. $verb is the call's verb, such as Read.
chat-timeline-verb-failed = Αποτυχία: { $verb }
# A background task row's tooltip. $id is the task's id.
chat-timeline-task-tip = Εργασία { $id }
# Why a worktree merge was refused, as a clause inside the sentence about the merge.
chat-timeline-worktree-why-conflicts = έχει συγκρούσεις με το βασικό
chat-timeline-worktree-why-child-dirty = έχει αλλαγές χωρίς commit
chat-timeline-worktree-why-root-dirty = το βασικό έχει αλλαγές χωρίς commit
chat-timeline-worktree-why-child-busy = μια συνεδρία σε αυτό εργάζεται ακόμη
chat-timeline-worktree-why-nothing-to-merge = δεν υπάρχει τίποτα για merge
chat-timeline-worktree-why-git-too-old = αυτό το git είναι πολύ παλιό
chat-timeline-worktree-why-not-live = δεν είναι πια ενεργό
chat-timeline-worktree-why-failed = απέτυχε
chat-timeline-tool-read = Ανάγνωση: { $target }
chat-timeline-tool-write = Εγγραφή: { $target }
chat-timeline-tool-edit = Επεξεργασία: { $target }
chat-timeline-tool-patch = Patch: { $target }
chat-timeline-tool-bash = Bash: { $target }
chat-timeline-tool-grep = Αναζήτηση κειμένου: { $target }
chat-timeline-tool-glob = Αναζήτηση ονομάτων: { $target }
chat-timeline-tool-list = Περιεχόμενα φακέλου: { $target }
chat-timeline-tool-fetch = Ανάκτηση: { $target }
chat-timeline-tool-search = Αναζήτηση στον ιστό: { $target }
chat-timeline-tool-subagent = Υποπράκτορας: { $target }
chat-timeline-tool-tasks = Λίστα εργασιών

# A file's right click menu: a tool line's, or an opened picture's.
chat-timeline-open-in-tab = Άνοιγμα σε καρτέλα
chat-timeline-open-diff-in-tab = Άνοιγμα diff σε καρτέλα
chat-timeline-open-in-image-viewer = Άνοιγμα στο πρόγραμμα προβολής εικόνων
chat-timeline-show-in-folder = Εμφάνιση στον φάκελο
