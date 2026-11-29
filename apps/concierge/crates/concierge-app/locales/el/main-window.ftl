## The main window: its sidebar, title bar, welcome screen, confirmations, notices, and the words the composer's meter and Harness-specific lines use.

# The composer's context meter, to a screen reader and in its tooltip. $percent is a whole number.
main-window-context-window-full = Το παράθυρο περιβάλλοντος είναι γεμάτο κατά { $percent }%
# The context panel once the window is mostly full. $harness is the Harness's name.
main-window-context-window-compacts = Το { $harness } συμπτύσσει τη συνομιλία όταν γεμίσει το παράθυρο.

# Above the composer when this Machine lacks the Task's Harness: the history reads, nothing can be sent. $harness is the Harness's name.
main-window-harness-missing = Αυτή η εργασία εκτελείται στο { $harness }, το οποίο δεν είναι εγκατεστημένο σε αυτόν τον υπολογιστή. Εγκαταστήστε το { $harness } για να τη συνεχίσετε εδώ.
# Under a Harness in a picker. $program is the command's name.
main-window-harness-pick-detail = Εκτελεί την εντολή { $program } σε αυτόν τον υπολογιστή.
# How the history names a Harness's own pick of a model or thinking level. $harness is the Harness's name.
main-window-harness-default = Προεπιλογή του { $harness }
# The composer's placeholder. $agent is the agent's name.
main-window-harness-ask-anything = Ρωτήστε τον { $agent } οτιδήποτε…
# The question card's note field. $agent is the agent's name.
main-window-harness-note-placeholder = Προσθέστε μια σημείωση για τον { $agent }
# The welcome line. $agent is the agent's name.
main-window-harness-welcome-question = Σε τι να δουλέψει ο { $agent };
# The Connectors button's tooltip. $count is already worded, such as "2 Connectors"; $agent is the agent's name.
main-window-harness-connectors-tooltip = { $count } που μπορεί να χρησιμοποιήσει ο { $agent } αυτής της εργασίας
# The Outputs panel's Work files heading tooltip. $agent is the agent's name.
main-window-harness-work-files-tooltip = Αρχεία που κράτησε ο { $agent } για τον εαυτό του, όπως στιγμιότυπα και αρχεία καταγραφής
# The tooltip of "Send without it" in the composer's strip. $agent is the agent's name.
main-window-harness-wont-reach-folder = Ο { $agent } δεν θα φτάσει στον φάκελο αυτού του μηνύματος
# The tooltip of "Send without it" under a message the daemon refused. $agent is the agent's name.
main-window-harness-wont-reach-unmapped = Ο { $agent } δεν θα φτάσει στους φακέλους που δεν έχει αντιστοιχίσει αυτό το μηχάνημα

## Notices about the daemon, Claude Code, the tray icon and the keyboard shortcut.

# The reason shown when nothing answers on the daemon's socket. $socket is its path.
main-window-status-nothing-answers = Τίποτα δεν απαντά στο { $socket }
# A notice's headline when the Mac has no menu-bar icon.
main-window-status-menu-bar-missing = Το Concierge δεν μπόρεσε να προσθέσει το εικονίδιό του στη γραμμή μενού.
# A notice's headline when the desktop has no tray icon.
main-window-status-tray-missing = Το Concierge δεν μπόρεσε να προσθέσει το εικονίδιό του στην περιοχή ειδοποιήσεων.
# What a missing menu-bar icon means for closing the window, when the Dock icon brings the app back.
main-window-status-tray-mac-returns = Το κλείσιμο αυτού του παραθύρου αφήνει το Concierge σε λειτουργία. Κάντε κλικ στο εικονίδιό του στο Dock για να ανοίξετε ξανά το παράθυρο και κλείστε το από το μενού του εικονιδίου στο Dock.
# What a missing menu-bar icon means for closing the window, when nothing brings the app back.
main-window-status-tray-mac-quits = Το κλείσιμο αυτού του παραθύρου κλείνει το Concierge.
# What a missing tray icon means for closing the window on Linux, when the app can be started again.
main-window-status-tray-linux-returns = Το κλείσιμο αυτού του παραθύρου αφήνει το Concierge σε λειτουργία. Ξεκινήστε ξανά το Concierge για να ανοίξετε αυτό το παράθυρο και κλείστε το με Ctrl+Q. Στο GNOME, εγκαταστήστε και ενεργοποιήστε την επέκταση AppIndicator για να έχετε εικονίδιο στην περιοχή ειδοποιήσεων.
# What a missing tray icon means for closing the window on Linux, when nothing brings the app back.
main-window-status-tray-linux-quits = Το κλείσιμο αυτού του παραθύρου κλείνει το Concierge. Στο GNOME, εγκαταστήστε και ενεργοποιήστε την επέκταση AppIndicator και μετά ξεκινήστε ξανά το Concierge.
# What to do when the global shortcut couldn't be bound, on the Mac.
main-window-status-hotkey-mac = Το Γρήγορο πάνελ εξακολουθεί να ανοίγει από το εικονίδιο της γραμμής μενού.
# What to do when the global shortcut couldn't be bound, on Linux. Keep the quoted command as it is.
main-window-status-hotkey-linux = Αντιστοιχίστε το «concierge-app --quick-panel» σε ένα πλήκτρο στις ρυθμίσεις πληκτρολογίου της επιφάνειας εργασίας σας.
# A notice's headline when the global keyboard shortcut couldn't be set up.
main-window-status-hotkey-failed = Το Concierge δεν μπόρεσε να ρυθμίσει τη συντόμευση πληκτρολογίου του.
# A notice's headline while the UI reaches the daemon for the first time.
main-window-status-connecting = Σύνδεση…
# A notice's headline while the connection to the daemon is coming back.
main-window-status-reconnecting = Επανασύνδεση…
# A notice's headline when the daemon isn't running.
main-window-status-not-running = Το Concierge δεν εκτελείται στο παρασκήνιο.
# The notice's detail when the daemon isn't running. $reason says why.
main-window-status-not-running-detail = Επιλέξτε «Επανάληψη» ή περιμένετε: το Concierge συνεχίζει να προσπαθεί. ({ $reason })
# A notice's headline when the daemon doesn't answer.
main-window-status-not-responding = Το Concierge δεν ανταποκρίνεται.
# The notice's detail when the daemon doesn't answer. $reason says why.
main-window-status-not-responding-detail = Επανεκκινήστε την υπηρεσία για να το διορθώσετε. Οι εργασίες που τρέχουν σταματούν και συνεχίζουν με το επόμενο μήνυμά σας. ({ $reason })
# A notice's headline when the daemon can't be reached for another reason.
main-window-status-cant-reach = Δεν είναι δυνατή η σύνδεση με το Concierge στο παρασκήνιο.
# A notice's headline when the check couldn't tell whether Claude Code is signed in.
main-window-status-claude-unknown = Το Concierge δεν μπόρεσε να διαπιστώσει αν έχει γίνει σύνδεση στο Claude Code.
# A notice's headline when the installed Claude Code is too old and its version is unknown. $oldest is a version number.
main-window-status-claude-old = Αυτό το Claude Code είναι παλαιότερο από την { $oldest }, την παλαιότερη έκδοση που υποστηρίζει το Concierge.
# A notice's headline when the installed Claude Code is too old. $version and $oldest are version numbers.
main-window-status-claude-old-version = Το Claude Code { $version } είναι παλαιότερο από την { $oldest }, την παλαιότερη έκδοση που υποστηρίζει το Concierge.
# The notice's detail for an old Claude Code. Keep the quoted command as it is.
main-window-status-claude-update = Ενημερώστε το με «claude update» ή με τον τρόπο που το εγκαταστήσατε και ελέγξτε ξανά.
# A notice's headline when a Harness's check couldn't tell whether it is ready. $harness is its name.
main-window-status-harness-unknown = Το Concierge δεν μπόρεσε να διαπιστώσει αν το { $harness } είναι έτοιμο.
# A notice's headline when the daemon couldn't be asked about Claude Code.
main-window-status-claude-check-failed = Δεν ήταν δυνατός ο έλεγχος του Claude Code.

## The line under the Task header while changes wait for the turn at work to end.

# A waiting change, joined into the line below; starts lowercase. $project is the Project's name.
main-window-waiting-moves = { $first ->
    [yes] Μετακινείται στο έργο { $project }
   *[no] μετακινείται στο έργο { $project }
}
# A waiting change when the Project's name isn't known yet; starts lowercase.
main-window-waiting-moves-unnamed = { $first ->
    [yes] Μετακινείται στο νέο της έργο
   *[no] μετακινείται στο νέο της έργο
}
# A waiting change; starts lowercase. $level is an Access level's name.
main-window-waiting-access-level = { $first ->
    [yes] Αλλάζει σε { $level }
   *[no] αλλάζει σε { $level }
}
# A waiting change; starts lowercase. $grant is a Grant's name.
main-window-waiting-grant = { $first ->
    [yes] Ενεργοποιείται: { $grant }
   *[no] ενεργοποιείται: { $grant }
}
# A waiting change; starts lowercase.
main-window-waiting-connectors = { $first ->
    [yes] Εφαρμόζονται οι νέες ρυθμίσεις των Connectors
   *[no] εφαρμόζονται οι νέες ρυθμίσεις των Connectors
}
# A waiting change; starts lowercase.
main-window-waiting-writable = { $first ->
    [yes] Επιτρέπεται η ανάγνωση και η εγγραφή σε έναν φάκελο
   *[no] επιτρέπεται η ανάγνωση και η εγγραφή σε έναν φάκελο
}
# Joins the waiting changes. $rest is the comma-separated earlier ones, $last the final one.
# Same as English.
main-window-waiting-comma = { $rest }, { $next }
main-window-waiting-and = { $rest } και { $last }
# The line under the Task header. $changes lists what waits, as "Moves into Taxes and switches to Full access".
main-window-waiting-line = { $changes } όταν τελειώσει ο γύρος.

# What the sidebar calls a Task that has no title yet.
main-window-untitled-task = Νέα εργασία

## The Task rows: what a turn did and what the Task is doing now.

# What a turn did to its files, when it only changed some. $count is how many.
main-window-tally-changed = { $count ->
    [one] { $count } αρχείο άλλαξε
   *[other] { $count } αρχεία άλλαξαν
}
# What a turn did to its files, when it only created some. $count is how many.
main-window-tally-created = { $count ->
    [one] { $count } αρχείο δημιουργήθηκε
   *[other] { $count } αρχεία δημιουργήθηκαν
}
# What a turn did to its files, when it created some and changed others.
main-window-tally-created-changed = { $created ->
    [one] { $created } αρχείο δημιουργήθηκε, { $changed } άλλαξαν
   *[other] { $created } αρχεία δημιουργήθηκαν, { $changed } άλλαξαν
}
# What the Task is doing, in a word: its message is on its way.
main-window-activity-sending = Αποστολή
# What the Task is doing, in a phrase: it asked a question.
main-window-activity-waiting = Αναμονή για την απάντησή σας
# What the Task is doing, in a word: the agent is writing its answer.
main-window-activity-writing = Γράφει
# What the Task is doing when several tools run at once. $count is how many.
main-window-activity-running-tools = { $count ->
    [one] Εκτελεί { $count } εργαλείο
   *[other] Εκτελεί { $count } εργαλεία
}
# What the Task is doing, in a word: the agent is thinking.
main-window-activity-thinking = Σκέφτεται
# The name a failure gives a tool call whose tool has no name.
main-window-failed-last-tool = Η τελευταία κλήση εργαλείου
# What a failed turn says. $name is the tool's name.
main-window-tool-failed = Το { $name } απέτυχε
# What a failed turn says, with the reason. $name is the tool's name, $why the first line of its output.
main-window-tool-failed-why = Το { $name } απέτυχε: { $why }

## The settings list's groups and sections.

# A heading over a group of settings sections.
main-window-group-app = Εφαρμογή
# A heading over a group of settings sections.
main-window-group-tasks = Εργασίες
# A heading over a group of settings sections.
main-window-group-you = Εσείς
# A heading over a group of settings sections.
main-window-group-help = Βοήθεια
# A settings section's name in the list; keep it short.
main-window-section-general = Γενικά
# A settings section's name in the list; keep it short.
main-window-section-hotkeys = Συντομεύσεις
# A settings section's name in the list; keep it short.
main-window-section-defaults = Προεπιλογές για νέες εργασίες
# A settings section's name in the list; keep it short.
main-window-section-account = Λογαριασμός
# A settings section's name in the list; keep it short.
# Same as English.
main-window-section-connectors = Connectors
# A settings section's name in the list; keep it short.
# Same as English.
main-window-section-ensemblr = Ensemblr Bridge
# A settings section's name in the list; keep it short.
main-window-section-skills = Δεξιότητες
# A settings section's name in the list; keep it short.
main-window-section-network = Δίκτυο
# A settings section's name in the list; keep it short.
main-window-section-storage = Εργασίες και αποθήκευση
# A settings section's name in the list; keep it short.
main-window-section-diagnostics = Διαγνωστικά
# A settings section's name in the list; keep it short.
main-window-section-about = Σχετικά

## The sidebar's foot and the notice banner.

# A Task mark's tooltip while it works.
main-window-mark-working = Εργάζεται
# A Task mark's tooltip while it waits for the user.
main-window-mark-needs-you = Χρειάζεται εσάς
# A Task mark's tooltip when its last turn failed.
main-window-mark-failed = Απέτυχε
# At the foot of the sidebar while the connection to the daemon comes back; keep it short.
main-window-problem-reconnecting = Επανασύνδεση…
# At the foot of the sidebar when the daemon isn't running; keep it short.
main-window-problem-not-running = Το Concierge δεν εκτελείται
# At the foot of the sidebar when the daemon doesn't answer; keep it short.
main-window-problem-not-responding = Το Concierge δεν ανταποκρίνεται
# At the foot of the sidebar when the daemon can't be reached; keep it short.
main-window-problem-cant-reach = Το Concierge δεν είναι προσβάσιμο
# The Settings button's tooltip. $keys is its keyboard shortcut.
main-window-settings-tip = Ρυθμίσεις ({ $keys })
# The tooltip of a notice's close button.
main-window-dismiss = Παράβλεψη
# A notice's button; keep it short.
main-window-remedy-try-again = Επανάληψη
# A notice's button; keep it short.
main-window-remedy-check-again = Νέος έλεγχος
# A notice's button; keep it short.
main-window-remedy-got-it = Εντάξει
# A notice's button; keep it short.
main-window-remedy-restart-when-idle = Επανεκκίνηση όταν είναι αδρανές
# A notice's button; keep it short.
main-window-remedy-restart-now = Άμεση επανεκκίνηση
# A notice's button; keep it short.
main-window-remedy-cancel = Άκυρο
# A notice's button; keep it short.
main-window-remedy-restart-service = Επανεκκίνηση υπηρεσίας

# A Task mark's label while it waits for the user's answer to a question.
main-window-mark-needs-your-answer = Χρειάζεται την απάντησή σας
# What a Task says while another Machine is at work on a message from another Account. $by is that Account, $machine the Machine.
main-window-elsewhere-working-on = Επεξεργάζεται το μήνυμα του { $by } στο { $machine }
# What a Task says while another Machine is at work on it. $machine is the Machine's name.
main-window-elsewhere-at-work = Σε εξέλιξη στο { $machine }
# The note under a long tool text that was cut. $count is how many characters are not shown.
main-window-more-characters = { $count ->
    [one] … ακόμα { $count } χαρακτήρας
   *[other] … ακόμα { $count } χαρακτήρες
}

## The sidebar's Automations and the row menus shared by Automations, Projects and Tasks.

# The question when the user leaves the Automation editor with unsaved edits.
main-window-automation-discard-question = Να αποθηκευτούν οι αλλαγές σε αυτόν τον αυτοματισμό;
# A button in that question; keep it short.
main-window-automation-keep-editing = Συνέχεια επεξεργασίας
# A button in that question; keep it short.
main-window-automation-discard = Απόρριψη
# A button in that question; keep it short.
main-window-automation-save = Αποθήκευση
# The sidebar's placeholder when there are no Automations.
main-window-automations-none = Κανένας αυτοματισμός ακόμα
# The sidebar section's heading over the Automations.
main-window-automations-heading = Αυτοματισμοί
# The sidebar row that starts a new Automation.
main-window-new-automation = Νέος αυτοματισμός
# A row menu's item that renames the row.
main-window-rename = Μετονομασία
# A row menu's item that turns an Automation's Trigger off.
main-window-automation-disable = Απενεργοποίηση
# A row menu's item that turns an Automation's Trigger on.
main-window-automation-enable = Ενεργοποίηση
# A row menu's item that opens the dialog moving a thing to another Account.
main-window-move-to-account = Μετακίνηση σε λογαριασμό…
# A row menu's item that deletes the row; the question follows.
main-window-delete = Διαγραφή…
# A row menu's submenu that moves a thing into a Project.
main-window-move-to-project = Μετακίνηση σε έργο
# The submenu's item that takes a thing out of any Project.
main-window-no-project = Χωρίς έργο

## The title bar's buttons.

# The tooltip of the title bar's button while the sidebar is shown.
main-window-title-hide-sidebar = Απόκρυψη πλαϊνής στήλης
# The tooltip of the title bar's button while the sidebar is hidden.
main-window-title-show-sidebar = Εμφάνιση πλαϊνής στήλης
# The tooltip of the window's minimize button.
main-window-title-minimize = Ελαχιστοποίηση
# The tooltip of the window's restore button.
main-window-title-restore = Επαναφορά
# The tooltip of the window's maximize button.
main-window-title-maximize = Μεγιστοποίηση
# The tooltip of the window's close button.
main-window-title-close = Κλείσιμο

## The sidebar's Projects.

# The label of the dialog button that confirms a deletion; keep it short.
main-window-confirm-delete = Διαγραφή
# The placeholder of the box a new Project is named in.
main-window-project-name-placeholder = Ονομάστε το έργο
# The sidebar's placeholder when there are no Projects.
main-window-projects-none = Κανένα έργο ακόμα
# The sidebar section's heading over the Projects.
main-window-projects-heading = Έργα
# The tooltip of the button that starts a new Project.
main-window-project-new-tip = Νέο έργο
# The tooltip of the line under the naming box, which moves the new Project to the next Account. $account is that Account's name.
main-window-project-account-tip = Κάντε κλικ για { $account }
# The tooltip of a Project row's button that starts a Task in it.
main-window-project-new-task-tip = Νέα εργασία σε αυτό το έργο
# The tooltip of a Project row's menu button.
main-window-project-actions = Ενέργειες έργου
# The tooltip of a folded Project's chevron.
main-window-project-show-tasks = Εμφάνιση των εργασιών του
# The tooltip of an open Project's chevron.
main-window-project-fold-tasks = Σύμπτυξη των εργασιών του
# A Project menu's item that opens the Project.
main-window-project-open = Άνοιγμα έργου
# A Project menu's item that opens the Project's Connectors.
# Same as English.
main-window-project-connectors = Connectors…
# A Project menu's item that opens the Project's Instructions.
main-window-project-instructions = Οδηγίες
# A Project menu's item that attaches a Folder.
main-window-project-attach-folder = Σύνδεση φακέλου
# A Project menu's item that attaches a Folder the agent can only read.
main-window-project-attach-folder-read-only = Σύνδεση φακέλου μόνο για ανάγνωση
# A Project menu's item that asks where the Project goes.
main-window-project-move-to = Μετακίνηση σε…
# A Project row's tooltip when it has no Folders. $name is the Project's name; the name goes on the first line.
main-window-project-tooltip-no-folders = { $name }
    Κανένας φάκελος ακόμα
# The tooltip of the arrow beside New Chat.
main-window-new-menu-tip = Περισσότεροι τρόποι έναρξης
# An item of the menu beside New Chat.
main-window-new-cowork-task = Νέα εργασία Cowork
# An item of the menu beside New Chat.
main-window-new-project = Νέο έργο

## The sidebar's Tasks.

# The sidebar section's heading over the pinned Tasks.
main-window-tasks-pinned = Καρφιτσωμένες
# The sidebar's placeholder when there are no Tasks.
main-window-tasks-none = Οι εργασίες σας εμφανίζονται εδώ
# The sidebar section's heading over the Tasks.
main-window-tasks-heading = Εργασίες
# A Task menu's item that unpins the Task.
main-window-task-unpin = Ξεκαρφίτσωμα
# A Task menu's item that pins the Task.
main-window-task-pin = Καρφίτσωμα
# A Task menu's item that opens its Project's directory in the file manager.
main-window-task-open-project-directory = Άνοιγμα φακέλου έργου
# The Move to Project submenu's disabled item when there are no Projects.
main-window-task-no-projects = Κανένα έργο ακόμα
# The Move to Project submenu's item that takes the Task out of its Project.
main-window-task-remove-from-project = Αφαίρεση από το έργο
# The question before deleting a Task. $title is the Task's title.
main-window-task-delete-question = Διαγραφή του «{ $title }»;

## The Setup screen and the welcome screen.

# The Setup screen's title.
main-window-setup-title = Ρύθμιση του Concierge
# The Setup screen's first paragraph.
main-window-setup-intro = Το Concierge χρειάζεται ένα από τα Claude Code, Codex ή Pi εγκατεστημένο σε αυτόν τον υπολογιστή και με ενεργή σύνδεση. Ρυθμίστε το Claude Code ή το Codex παρακάτω.
# What the Setup screen says while the daemon restarts to use a Harness it found. $harness is the Harness's name.
main-window-setup-restarting = Βρέθηκε το { $harness }. Το Concierge επανεκκινεί την υπηρεσία παρασκηνίου του για να το χρησιμοποιήσει…
# The line beside the Pi documentation button.
main-window-setup-pi-works = Το Pi λειτουργεί επίσης. Ρυθμίστε το από την τεκμηρίωσή του.
# The button that opens Pi's documentation.
main-window-setup-pi-docs = Τεκμηρίωση του Pi
# The Setup screen's button that checks the Harnesses again; keep it short.
main-window-setup-check-again = Νέος έλεγχος
# The welcome screen's hint under the question.
main-window-welcome-hint = Ξεκινήστε μια συνομιλία, δουλέψτε σε έναν από τους φακέλους σας ή συνεχίστε μια εργασία από την πλαϊνή στήλη.
# The welcome screen's button that starts a Chat; keep it short.
main-window-welcome-new-chat = Νέα συνομιλία
# The welcome screen's button that starts a Cowork task; keep it short.
main-window-welcome-new-cowork = Νέα εργασία Cowork
# The title of the pane shown while nothing answers for the daemon.
main-window-offline-title = Το Concierge δεν μπορεί να συνδεθεί με την υπηρεσία παρασκηνίου του
# The line under that title.
main-window-offline-detail = Οι συνομιλίες, οι εργασίες και οι αυτοματισμοί σας επανέρχονται μόλις απαντήσει. Το Concierge συνεχίζει να προσπαθεί.
# The pane's button that reaches for the daemon again; keep it short.
main-window-offline-try-again = Επανάληψη

## The sidebar's search.

# The placeholder of the sidebar's search box.
main-window-search-placeholder = Αναζήτηση σε όλες τις εργασίες
# The sidebar section's heading over the search hits.
main-window-search-results = Αποτελέσματα αναζήτησης
# The sidebar's placeholder when a search matches nothing.
main-window-search-no-match = Δεν ταιριάζει τίποτα
# The sidebar's placeholder in an Account group with nothing in it.
main-window-nothing-here = Τίποτα εδώ ακόμα
# The tooltip over an Account's heading when the Account syncs. $name is the Account's name, $host the server it syncs through.
main-window-account-syncs-through = { $name }
    Συγχρονίζεται μέσω του { $host }

# The line under the new Project's naming box. $account is the Account it will go in.
main-window-project-in-account = Στο { $account }

## Notices about an app and a background service of different versions.

# The notice's title when the background service is newer than the app.
main-window-skew-newer-title = Κλείστε το Concierge και ανοίξτε το ξανά για να ενημερωθεί.
# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-newer-detail = Η εφαρμογή έχει έκδοση { $app } και η υπηρεσία παρασκηνίου της έχει έκδοση { $daemon }.
# The notice's title when the app was updated under a running background service.
main-window-skew-older-title = Το Concierge ενημερώθηκε. Επανεκκινήστε την υπηρεσία παρασκηνίου του για να ολοκληρωθεί η ενημέρωση.
# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-older-detail = Η εφαρμογή έχει έκδοση { $app }, ενώ η υπηρεσία εκτελεί ακόμη την έκδοση { $daemon }. Αν επιλέξετε επανεκκίνηση σε αδράνεια, η υπηρεσία θα περιμένει να ολοκληρωθούν οι ενεργές εργασίες. Αν την επανεκκινήσετε τώρα, οι εργασίες θα σταματήσουν και θα συνεχιστούν με το επόμενο μήνυμά σας.
# The notice's title while the app asks the service to restart.
main-window-skew-asking = Αίτημα επανεκκίνησης προς την υπηρεσία παρασκηνίου…
# Under the waiting title: when the restart happens.
main-window-skew-waiting-detail = Η επανεκκίνηση γίνεται μόλις ολοκληρωθούν.
# The notice's title while the service restarts.
main-window-skew-restarting = Επανεκκίνηση της υπηρεσίας παρασκηνίου…
# The notice's title when the service couldn't be asked to restart.
main-window-skew-failed = Το Concierge δεν κατάφερε να ζητήσει επανεκκίνηση από την υπηρεσία παρασκηνίου του.
# The notice's title while the restart waits for working Tasks. $busy is how many.
main-window-skew-waiting-title = { $busy ->
        [one] Επανεκκίνηση μόλις ολοκληρωθεί 1 εργασία…
       *[other] Επανεκκίνηση μόλις ολοκληρωθούν { $busy } εργασίες…
    }
# The notice's title when the app is older than a service that speaks another protocol.
main-window-skew-incompatible-newer-title = Ενημερώστε το Concierge για να συνεχίσετε.
# Under that title. $app and $daemon are the two protocol versions.
main-window-skew-incompatible-newer-detail = Μετά ανοίξτε το ξανά. Αυτή η εφαρμογή είναι παλαιότερη από την υπηρεσία παρασκηνίου της ({ $app } και { $daemon }).
# The notice's title when the service speaks an older protocol than the app.
main-window-skew-incompatible-older-title = Επανεκκινήστε την υπηρεσία για να ολοκληρωθεί η ενημέρωση.
# Under that title.
main-window-skew-incompatible-older-detail = Οι εργασίες που τρέχουν σταματούν και συνεχίζουν με το επόμενο μήνυμά σας.
# The notice's title when the protocol versions are equal but the service refuses.
main-window-skew-incompatible-equal-title = Επανεκκινήστε το Concierge για να ταιριάξουν οι εκδόσεις.

# The header's menu entry for the Task's own scratch folder.
main-window-place-scratch = Πρόχειρος χώρος
# The header's menu entry for the Project's own folder.
main-window-place-project-directory = Φάκελος έργου
