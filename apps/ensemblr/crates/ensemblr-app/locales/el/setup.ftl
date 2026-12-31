## Setup: each check's name, its pill and problem, its fix buttons, the footer's rollup, and the wizard's two project dialogs (Clone GitHub repo, Create Project).

# A setup check's name, in Setup, Diagnostics and the wizard.
# Same as English.
setup-name-config = config.json
setup-name-store = Αποθήκη του Ensemblr
setup-name-root = Ριζικός φάκελος
setup-name-shell = Shell σύνδεσης
setup-name-keyring = Θησαυροφυλάκιο κλειδιών
# Same as English.
setup-name-git = Git
# Same as English.
setup-name-forge-installed = { $forge ->
    [gitlab] GitLab CLI
   *[other] GitHub CLI
}
setup-name-forge-signed-in = { $forge ->
    [gitlab] Σύνδεση στο GitLab
   *[other] Σύνδεση στο GitHub
}
# Same as English.
setup-name-linear = Linear

# The name of Ensemblr's built-in test agent, shown where a Harness is named.
setup-harness-fake = Πράκτορας δοκιμών

# A check's state, as its pill says it. Keep each pill short.
setup-state-pending = Δεν ελέγχθηκε
setup-state-running = Έλεγχος
setup-state-passed = Έτοιμο
setup-state-failed = Χρειάζεται διόρθωση

# A check's problem in a pill's few words, the same in Setup, Diagnostics and the wizard. Keep each short.
setup-word-config-unparseable = Δεν διαβάζεται
setup-word-root = Δεν χρησιμοποιείται
setup-word-root-shared = Φάκελος σε χρήση
setup-word-shell-fallback = Προεπιλεγμένο PATH
setup-word-low-disk = Λίγος χώρος
setup-word-keyring-unavailable = Δεν απαντά
setup-word-keyring-fallback = Σε αρχείο
setup-word-not-installed = Δεν είναι εγκατεστημένο
setup-word-git-old = Πολύ παλιό για worktree
setup-word-too-old = Πολύ παλιά
setup-word-not-signed-in = Δεν είναι συνδεδεμένο
setup-word-not-connected = Δεν είναι συνδεδεμένο
setup-word-linear-reconnect = Νέα σύνδεση
setup-word-timed-out = Δεν απάντησε
setup-word-exited = Απέτυχε

# A Harness check's problem in a pill's few words. Keep each short.
setup-word-harness-not-executable = Δεν εκτελείται
setup-word-harness-version-unreadable = Άγνωστη έκδοση
setup-word-harness-no-models = Χωρίς μοντέλα

# A Harness that runs on a version older than any Ensemblr was tested with: muted, the same words in Setup, Diagnostics and Settings › Harnesses.
setup-untested = Λειτουργεί · μη δοκιμασμένη έκδοση

# The tooltip of the small mark beside a Harness whose version is newer than any Ensemblr was tested with. Reassuring: the Harness is Ready.
setup-newer = Αυτή η έκδοση είναι νεότερη από όσες έχουν δοκιμαστεί με το Ensemblr. Θα πρέπει να λειτουργεί κανονικά, αλλά το Ensemblr ίσως να μην υποστηρίζει πλήρως ορισμένες νέες λειτουργίες.

# A Harness that answered but whose models couldn't be read, under its name in Setup and on the onboarding card.
setup-models-unreadable = Απάντησε, αλλά το Ensemblr δεν μπόρεσε να διαβάσει τα μοντέλα του.
# The pill of that Harness: quiet, as the footer says it. Keep it short.
setup-models-unreadable-state = Τα μοντέλα δεν διαβάζονται
# What Check again does for it, the line after that sentence.
setup-models-unreadable-next = Το «Νέος έλεγχος» του ζητά ξανά τα μοντέλα του.

# The line over a sign-in command for a Workspace on another Environment, whose daemon this computer's Sign in can't reach. $environment is the Environment's name.
setup-run-on = Εκτελέστε αυτό στο { $environment }:

# What a check that passed found, when it says nothing else.
setup-passed-config = Διαβάστηκε χωρίς προβλήματα.
setup-passed-store = Ανοιχτή.
setup-passed-root = Το Ensemblr μπορεί να κρατά εδώ τους κλώνους και τους χώρους εργασίας του.
setup-passed-shell = Το PATH του shell σύνδεσής σας φτάνει σε κάθε πράκτορα.
setup-passed-keyring = Τα μυστικά φυλάσσονται στο θησαυροφυλάκιο κλειδιών του συστήματος.
setup-passed-installed = Εγκατεστημένο.
# $forge is the forge the CLI is for: github, gitlab or other.
setup-passed-forge-signed-in = { $forge ->
    [gitlab] Συνδεδεμένο στο GitLab.
   *[other] Συνδεδεμένο στο github.com.
}
setup-passed-harness = Εγκατεστημένο και συνδεδεμένο.
setup-passed-linear = Συνδεδεμένο.

# What a pending check waits for.
setup-pending-later = Έρχεται σε επόμενη έκδοση.
setup-pending-not-checked = Δεν έχει ελεγχθεί ακόμη.

# What a check that warns or fails found. $line and $column say where config.json stopped reading.
setup-problem-config-unparseable = Το config.json δεν διαβάζεται στη γραμμή { $line }, στήλη { $column }. Το Ensemblr χρησιμοποιεί το τελευταίο καλό αντίγραφο μέχρι να διορθωθεί.
# $dirs names the managed folders, such as "repos/ and workspaces/"; $count is how many there are.
setup-problem-root-shared = { $dirs } { $count ->
    [one] περιέχει ήδη
   *[other] περιέχουν ήδη
} κάτι: ένα άλλο αντίγραφο του Ensemblr μπορεί να χρησιμοποιεί αυτόν τον φάκελο.
setup-problem-shell-fallback = Το PATH του shell σύνδεσής σας δεν μπόρεσε να διαβαστεί, οπότε οι πράκτορες παίρνουν το δικό του Ensemblr.
# $free is a size such as "1.5 GB".
setup-problem-low-disk = Μόνο { $free } ελεύθερα εκεί όπου το Ensemblr κρατά την αποθήκη του.
setup-problem-keyring-unavailable = Το θησαυροφυλάκιο κλειδιών του συστήματος δεν απαντά.
setup-problem-keyring-fallback = Τα μυστικά φυλάσσονται στο δικό του αρχείο του Ensemblr, όπως επιλέξατε.
# $version is the installed Git version; $major and $minor the oldest one that works.
setup-problem-git-old = Το Git { $version } είναι παλαιότερο από το { $major }.{ $minor }, οπότε ένα θυγατρικό worktree δεν μπορεί να γίνει merge πίσω.
setup-problem-git-missing = Το Git δεν είναι εγκατεστημένο. Το Ensemblr το χρειάζεται για τους χώρους εργασίας.
# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-missing = { $forge ->
    [gitlab] Το GitLab CLI, glab, δεν είναι εγκατεστημένο. Τα αιτήματα συγχώνευσης δεν θα λειτουργούν χωρίς αυτό.
   *[other] Το GitHub CLI, gh, δεν είναι εγκατεστημένο. Τα pull request δεν θα λειτουργούν χωρίς αυτό.
}
# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-signed-out = { $forge ->
    [gitlab] Το GitLab CLI δεν είναι συνδεδεμένο. Τα αιτήματα συγχώνευσης δεν θα λειτουργούν μέχρι να συνδεθεί.
   *[other] Το GitHub CLI δεν είναι συνδεδεμένο. Τα pull request δεν θα λειτουργούν μέχρι να συνδεθεί.
}
# $hosts lists the GitLab hosts a Project needs glab to be signed in to, such as "gitlab.com, git.acme.dev".
setup-problem-glab-signed-out-hosts = Το GitLab CLI δεν είναι συνδεδεμένο στο { $hosts }. Τα αιτήματα συγχώνευσης εκεί δεν θα λειτουργούν μέχρι να συνδεθεί.
# $minimum is the oldest glab version that works, such as 1.122.0.
setup-problem-glab-old = Το glab είναι παλαιότερο από την έκδοση { $minimum }, την πρώτη από την οποία το Ensemblr μπορεί να διαβάσει με ποιον λογαριασμό είστε συνδεδεμένοι. Ενημερώστε το με το Homebrew ή από τη σελίδα εγκατάστασης του GitLab.
setup-problem-linear-not-connected = Δεν έχει συνδεθεί λογαριασμός Linear.
setup-problem-linear-reconnect = { $count ->
    [one] { $count } λογαριασμός Linear χρειάζεται νέα σύνδεση.
   *[other] { $count } λογαριασμοί Linear χρειάζονται νέα σύνδεση.
}
setup-problem-timed-out = Δεν απάντησε μέσα σε 10 δευτερόλεπτα.
# $status is the exit status of the check's command.
setup-problem-exited = Η εντολή του ελέγχου απέτυχε με κατάσταση { $status }.
setup-problem-exited-unknown = Ο έλεγχος δεν μπόρεσε να εκτελεστεί.

# A Harness check's problem, as a sentence.
setup-harness-problem-not-installed = Δεν είναι εγκατεστημένο.
# $path is where Ensemblr looked for the program.
setup-harness-problem-not-executable = Το { $path } δεν μπορεί να εκτελεστεί.
setup-harness-problem-version-unreadable = Εκτελέστηκε αλλά δεν είπε την έκδοσή του.
setup-harness-problem-not-signed-in = Δεν είναι συνδεδεμένο.
setup-harness-problem-no-models = Δεν προσφέρει μοντέλο που το Ensemblr μπορεί να εκτελέσει.
setup-harness-problem-probe-timed-out = Δεν απάντησε εγκαίρως.
setup-harness-problem-untested = Η έκδοση { $version } δεν έχει δοκιμαστεί ακόμη με το Ensemblr.

# A Harness older than Ensemblr can run, under its name. version: the oldest that works.
setup-harness-problem-too-old = Το Ensemblr χρειάζεται την έκδοση { $version } ή νεότερη.

# The managed folders, named, when there are none.
setup-managed-none = Ο φάκελος
# The managed folders, named, when there are two or more. $rest is the earlier names joined by commas, $last the final name.
setup-managed-list = { $rest } και { $last }

# A fix's button: runs a command the user copies. Keep it short.
setup-fix-run-in-terminal = Εκτέλεση σε τερματικό
# Says where a sign-in's terminal opened. $workspace is the Workspace's name.
setup-fix-terminal-started = Ανοίξτε το Dock στο «{ $workspace }» για να ολοκληρώσετε τη σύνδεση.
# A fix's button: opens a page of instructions. Keep it short.
setup-fix-open-instructions = Άνοιγμα οδηγιών
# A fix's button; $pane is a Settings pane's name. Keep it short.
setup-fix-open-pane = Άνοιγμα: { $pane }
# A fix's button: opens config.json in the editor. Keep it short.
setup-fix-open-config = Άνοιγμα του config.json
# A fix's button: picks a program from disk. Keep it short.
setup-fix-choose-program = Επιλογή προγράμματος
# A fix's button: picks another root folder. Keep it short.
setup-fix-choose-root = Επιλογή άλλου φακέλου

# The toast after a fix's command was copied.
setup-copied = Αντιγράφηκε. Εκτελέστε το σε τερματικό και μετά ελέγξτε ξανά.
# Runs one check again. Keep it short.
setup-retry = Νέος έλεγχος
# Diagnostics' one button that runs every check again. Keep it short.
setup-check-all = Νέος έλεγχος όλων
# Under a command a fix offers.
setup-run-then-check = Εκτελέστε αυτό σε τερματικό και μετά επιλέξτε «Νέος έλεγχος»:

# A fact under a check: a version. $version is the version number.
setup-fact-version = Έκδοση { $version }
# A fact under a check: the account a tool is signed in as.
setup-fact-account = Συνδεδεμένο ως { $account }
# One GitLab account in a signed-in row. $user is the login, $host the host such as gitlab.com.
setup-fact-host-account = { $user } στο { $host }
# A GitLab host glab is signed in to when it didn't say the user. $host is the host.
# Same as English.
setup-fact-host = { $host }
# A GitLab host whose token comes from the environment. $host is the host, $variable the variable's name, such as GITLAB_TOKEN.
setup-fact-host-environment = { $host }, από { $variable }
# The same with the login. $user is the login.
setup-fact-host-account-environment = { $user } στο { $host }, από { $variable }

# A size in bytes; $value is a whole number.
setup-bytes-plain = { $value } byte
# A size in a larger unit; $value is a number such as 15 or 1.5, $unit is KB, MB, GB or TB.
setup-bytes-unit = { $value } { $unit }

# The footer popover's setup line while checks run.
setup-summary-checking = Έλεγχος εγκατάστασης…
# The footer popover's setup line when everything is fine.
setup-summary-ready = Ρυθμισμένο και έτοιμο
# The footer popover's setup line when something deserves a look.
setup-summary-looking = { $count ->
    [one] Έτοιμο, με { $count } θέμα προς έλεγχο
   *[other] Έτοιμο, με { $count } θέματα προς έλεγχο
}
# The footer popover's setup line when no agent works.
setup-summary-not-ready = Κανένας πράκτορας δεν είναι έτοιμος ακόμη

# The popover's heading over the checks.
setup-heading = Εγκατάσταση
# Opens Settings → Diagnostics.
setup-open-diagnostics = Άνοιγμα διαγνωστικών
# Opens Settings.
setup-settings = Ρυθμίσεις

# The toast after the diagnostics bundle was copied. $path is where it was saved.
setup-bundle-copied = Το πακέτο διαγνωστικών αντιγράφηκε. Αποθηκεύτηκε στο { $path }.
# Shows the saved bundle in its folder.
setup-show-in-folder = Εμφάνιση στον φάκελο

## The wizard's project dialogs (phase 15 §1.6).

# Its Location row.
setup-location = Τοποθεσία
# Where a clone or a new project goes when no folder was chosen and the root isn't known yet.
setup-default-folder = Ο φάκελος repos του Ensemblr
# Picks another folder. Keep it short.
setup-browse = Αναζήτηση
# The clone dialog's confirm button. Keep it short.
setup-clone = Κλωνοποίηση
# Its confirm button while the clone runs. Keep it short.
setup-cloning = Κλωνοποίηση…
# The clone dialog closed while its clone runs.
setup-clone-goes-on = Η κλωνοποίηση συνεχίζεται. Ο πρώτος χώρος εργασίας του ανοίγει όταν τελειώσει.
# Create project closed while the Project is made.
setup-create-goes-on = Το έργο εξακολουθεί να δημιουργείται. Ο πρώτος χώρος εργασίας του ανοίγει όταν είναι έτοιμο.
# Recent repos while the daemon is away.
setup-recent-offline = Τα αποθετήριά σας εμφανίζονται εδώ μόλις επανασυνδεθεί το Ensemblr.
# The row that clones what was typed. $repository is the text typed.
setup-clone-typed = Κλωνοποίηση του { $repository }
# The pill of a private repository. Keep it short.
setup-private = Ιδιωτικό

# Quick start's title.
setup-quick-start-title = Δημιουργία έργου
# Quick start's one line.
setup-quick-start-note = Δημιουργήστε έναν τοπικό φάκελο και αρχικοποιήστε ένα νέο αποθετήριο git.
# Its name field's label.
setup-name = Όνομα έργου
# The name field's placeholder.
setup-name-placeholder = το-νέο-μου-έργο
# Its parent folder row.
setup-parent = Γονικός φάκελος
# The Environment picker's tooltip in the flows that add a Project.
setup-environment-tip = Επιλέξτε τον υπολογιστή όπου θα μπει το έργο
# Quick start's line when asking `gh` for the owners failed. $why is the reason `gh` gave.
setup-kept-local = Μένει σε αυτόν τον υπολογιστή: { $why }
# Its confirm button. Keep it short.
setup-create = Δημιουργία
# The Create button while the repository is made. Keep it short.
setup-creating = Δημιουργία…
# Why an organization can't take a new repository: no access. Keep it short.
setup-blocked-no-access = Χωρίς πρόσβαση
# Why an organization can't take a new repository: only owners may. Keep it short.
setup-blocked-owners-only = Μόνο κάτοχοι
# A GitHub account the user owns, among the owners. $login is the account.
setup-owner-you = { $login } (εσείς)

# A fact under a forge CLI's check: its git protocol, https or ssh. $protocol is it in capitals.
setup-fact-git-protocol = Πρωτόκολλο Git { $protocol }

# Same as English.
setup-name-kaneo = Kaneo
setup-passed-kaneo = Συνδεδεμένο
setup-word-kaneo-reconnect = Απαιτείται επανασύνδεση
setup-word-kaneo-spec-refused = Η προδιαγραφή απορρίφθηκε
setup-word-kaneo-unreachable = Μη προσβάσιμο
setup-word-kaneo-key-ambiguous = Ασαφές κλειδί
setup-problem-kaneo-not-connected = Το Kaneo είναι προαιρετικό. Συνδέστε λογαριασμό στις Ρυθμίσεις › Ενσωματώσεις.
setup-problem-kaneo-reconnect = Συνδέστε ξανά τον λογαριασμό Kaneo στις Ρυθμίσεις › Ενσωματώσεις.
setup-problem-kaneo-spec-refused = Αυτή η εγκατάσταση Kaneo δεν παρέχει τις απαιτούμενες λειτουργίες API. Υποστηρίζονται από v2.29.3.
setup-problem-kaneo-unreachable = Δεν είναι δυνατή η πρόσβαση στο Kaneo. Ελέγξτε τη διεύθυνση και δοκιμάστε ξανά.
setup-problem-kaneo-key-ambiguous = Πολλά έργα Kaneo έχουν το κλειδί { $key }. Επιλέξτε αυτό που εννοείτε στις Ρυθμίσεις › { settings-rows-repository } › { settings-pane-issues }.
