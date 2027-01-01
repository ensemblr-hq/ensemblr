## Access levels, Grants, Approval modes and permission prompts. Access level and Grant names (Sandboxed, Folder access, Home access, Full access, Browser control, Computer use) are glossary terms and arrive as variables.

# The title of the question that comes first when a pick would start Never ask.
access-never-ask-title = Χρήση της λειτουργίας Χωρίς ερώτηση;

# What the question before Never ask says.
access-never-ask-detail =
    Με τη λειτουργία Χωρίς ερώτηση, ο πράκτορας διαγράφει αρχεία οριστικά χωρίς να ρωτήσει, ακόμη και σε έναν αυτοματισμό που δεν παρακολουθεί κανείς. Το Επίπεδο πρόσβασης εξακολουθεί να περιορίζει τι φτάνει.

# The button that goes ahead with Never ask. The other button is Cancel.
access-never-ask-confirm = Χρήση Χωρίς ερώτηση

# The Access level picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-change-note = Ένα χαμηλότερο επίπεδο σταματά αμέσως τον { $agent } σε αυτήν την εργασία· ένα υψηλότερο περιμένει να τελειώσει ο γύρος. Το επόμενο μήνυμά σας τον ξεκινά ξανά στο νέο επίπεδο.

# The Grant picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-grant-change-note = Η απενεργοποίηση μιας άδειας σταματά αμέσως τον { $agent } σε αυτήν την εργασία· η ενεργοποίηση περιμένει να τελειώσει ο γύρος. Το επόμενο μήνυμά σας τον ξεκινά ξανά.

# Why something that widens a Task's reach can't be chosen while a Task uses the computer: its pointer could choose it.
access-held-back = Όχι ενώ μια εργασία χρησιμοποιεί τον υπολογιστή σας.

# A Grant below its floor, when the floor is the top level. $level is an Access level name.
access-grant-needs-top = Απαιτεί { $level }.

# A Grant below its floor, when a higher level also works. $level is an Access level name.
access-grant-needs-higher = Απαιτεί { $level } ή υψηλότερο.

# A Grant only Claude Code can use, in a Task on another agent.
access-grant-needs-claude-code = Απαιτεί το Claude Code.
# What the Browser control Grant does. $agent is the agent's name.
access-grant-browser = Ο { $agent } χρησιμοποιεί το πραγματικό πρόγραμμα περιήγησής σας, όπου έχετε συνδεθεί.

# What the Computer use Grant does. $agent is the agent's name.
access-grant-computer = Ο { $agent } βλέπει την οθόνη και χειρίζεται το ποντίκι και το πληκτρολόγιο, με την άδειά σας σε κάθε γύρο.

# What the Sandboxed Access level allows. "Scratch", "Project" and "Memory" are glossary terms.
access-level-sandboxed = Αρχεία μόνο στον πρόχειρο χώρο της εργασίας και στον κατάλογο και τη μνήμη του έργου της.

# What the Folder access level allows.
access-level-folder = Ένα περιορισμένο shell και οι συνημμένοι φάκελοι.

# What the Home access level allows.
access-level-home = Ο αρχικός σας φάκελος εκτός από τα μυστικά, και ανοιχτό δίκτυο.

# What the Full access level allows.
access-level-full = Ενεργεί ως εσείς, χωρίς περιορισμό.

# An Access level's description followed by the Grant it would switch off. $note is the description, $grants the Grant names.
access-switches-off = { $note } Απενεργοποιεί: { $grants }.

# An Access level's description followed by the reason it can't be chosen. $note is the description, $reason the reason.
access-level-held-back = { $note } { $reason }

# Two or more names joined into one list. $rest is the earlier names, $last the final one.
access-list-and = { $rest } και { $last }

# The Grants button's label with no Grant on.
access-grants-none = Καμία άδεια

# The Grants button's label with several Grants on. $count is how many.
access-grants-many = { $count } άδειες

# The history line when Grants changed but none is named.
access-grants-changed = Οι άδειες άλλαξαν.

# The history line when Grants were switched on. $names is the Grant names.
access-grants-on = Ενεργοποιήθηκαν: { $names }.

# The history line when Grants were switched off. $names is the Grant names.
access-grants-off = Απενεργοποιήθηκαν: { $names }.

# The history line when some Grants were switched on and others off.
access-grants-on-off = Ενεργοποιήθηκαν: { $on }. Απενεργοποιήθηκαν: { $off }.

# The Task header's one button: Access level and Approval mode. Keep it short.
access-reach = { $level } · { $approval }

# The Task header's one button with at least one Grant on. Keep it short.
access-reach-grants = { $level } · { $approval } · { $grants }

# The reach menu's row that opens the Access levels. Keep it short.
access-row-level = Επίπεδο πρόσβασης: { $level }

# The reach menu's row that opens the Approval modes. Keep it short.
access-row-approval = Λειτουργία έγκρισης: { $approval }

# The reach menu's row that opens the Grants, with none on. Keep it short.
access-row-grants-none = Άδειες: καμία

# The reach menu's row that opens the Grants, with one on. Keep it short.
access-row-grants-one = Άδειες: { $grant }

# The reach menu's row that opens the Grants, with several on. Keep it short.
access-row-grants-many = Άδειες: { $count } ενεργές

# A permission prompt's sentence when the agent wants to run a command. $agent is the agent's name.
access-asked-bash = Ο { $agent } θέλει να εκτελέσει μια εντολή

# A permission prompt's sentence when the agent wants to read a file.
access-asked-read = Ο { $agent } θέλει να διαβάσει ένα αρχείο

# A permission prompt's sentence when the agent wants to write a file.
access-asked-write = Ο { $agent } θέλει να γράψει ένα αρχείο

# A permission prompt's sentence when the agent wants to change a file.
access-asked-edit = Ο { $agent } θέλει να αλλάξει ένα αρχείο

# A permission prompt's sentence when the agent wants to search the user's files.
access-asked-search-files = Ο { $agent } θέλει να αναζητήσει στα αρχεία σας

# A permission prompt's sentence when the agent wants to open a web page.
access-asked-web-fetch = Ο { $agent } θέλει να ανοίξει μια ιστοσελίδα

# A permission prompt's sentence when the agent wants to search the web.
access-asked-web-search = Ο { $agent } θέλει να αναζητήσει στον ιστό

# A permission prompt's sentence for a tool with no everyday words. $shown is the tool's name.
access-asked-other = Ο { $agent } θέλει να χρησιμοποιήσει το { $shown }

# Over a permission prompt or Questions: the Subagent that asks, by its Harness, such as "Codex".
access-asker = Υποπράκτορας στο { $harness }
# As above, with a few words on its work, such as "Check the totals".
access-asker-at-work = Υποπράκτορας στο { $harness }: { $description }

# The third answer on a permanent-delete prompt in Auto, when the scope is too long for the button.
access-allow-for-task = Να επιτραπεί για το υπόλοιπο αυτής της εργασίας

# The third answer's button when it names its scope. $what is the program or tool; keep it short.
access-allow-every = Να επιτρέπεται κάθε «{ $what }» σε αυτήν την εργασία

# The third answer's tooltip. $deleter is the deleting program or tool.
access-allow-every-note = Επιτρέπει κάθε επόμενο «{ $deleter }» σε αυτήν την εργασία χωρίς ερώτηση.

# How a permission prompt ended: allowed once.
access-outcome-allowed = Επιτράπηκε

# How a permission prompt ended: allowed for the rest of the Task. $deleter is the program or tool.
access-outcome-allowed-for-task-named = Επιτράπηκε το «{ $deleter }» για το υπόλοιπο αυτής της εργασίας

# How a permission prompt ended: allowed for the rest of the Task, with no program named.
access-outcome-allowed-for-task = Επιτράπηκε για το υπόλοιπο αυτής της εργασίας

# How a permission prompt ended: denied.
access-outcome-denied = Απορρίφθηκε

# How a permission prompt ended: withdrawn.
access-outcome-withdrawn = Αποσύρθηκε

# An Approval mode's name: Ask. Keep it short.
access-mode-ask = Ερώτηση

# An Approval mode's name: Auto. Keep it short.
access-mode-auto = Αυτόματα

# An Approval mode's name: Never ask. Keep it short.
access-mode-never-ask = Χωρίς ερώτηση

# Why a permission prompt asks: the Task's Approval mode is Ask, so every write, shell command and outbound action needs the user's answer. Shown on the prompt and its line in the history.
access-ask-reason-approval-mode = Η λειτουργία έγκρισης «Ερώτηση» ζητά τη συγκατάθεσή σας πριν από κάθε εγγραφή, εντολή κελύφους και εξερχόμενη ενέργεια.
# Why a permission prompt asks: the action deletes files for good.
access-ask-reason-permanent-delete = Αυτό διαγράφει μόνιμα αρχεία.
# Why a permission prompt asks: the action goes outside the Task's Access level.
access-ask-reason-outside-access-level = Αυτό ξεπερνά το επίπεδο πρόσβασης της εργασίας.
# Why a permission prompt asks: the Connector the call uses is set to Ask first.
access-ask-reason-connector-asks-first = Αυτός ο Connector έχει οριστεί σε «Ερώτηση πρώτα».
