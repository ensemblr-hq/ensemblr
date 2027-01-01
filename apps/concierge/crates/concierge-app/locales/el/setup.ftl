## Setup: the cards for Claude Code, Codex and Muse Code, installing and signing in, and Computer use's prompt and overlay.

# Status on a harness card: found, but Concierge has to restart to check it.
setup-status-found = Βρέθηκε

# Status on a harness card.
setup-status-not-installed = Δεν είναι εγκατεστημένο

# Setup status: the program is there, but too old to run a Task.
setup-status-too-old = Πολύ παλιά

# Status on a harness card.
setup-status-not-signed-in = Δεν έχει γίνει σύνδεση

# Status on a harness card.
setup-status-signed-in = Έγινε σύνδεση

# Status on a harness card when the check couldn't tell.
setup-status-unknown = Άγνωστο

# Detail under the Found status.
setup-detail-checks-after-restart = Ο έλεγχος γίνεται μετά την επανεκκίνηση του Concierge

# Detail on a harness card. $version is a version number such as 2.1.296.
setup-detail-version = Έκδοση { $version }

# The version of a program too old to run a Task, and the oldest one that can.
setup-detail-too-old = Έκδοση { $version }. Το Concierge χρειάζεται την { $oldest } ή νεότερη.

# Shown while an install runs. $harness is Claude Code, Codex or Muse Code.
setup-fix-installing = Εγκατάσταση του { $harness }…

# Shown while an install brings a program that is too old up to date. $harness is Claude Code, Codex or Muse Code.
setup-fix-updating = Ενημέρωση του { $harness }…

# Shown while signing in happens in the browser.
setup-fix-finish-signing-in = Ολοκληρώστε τη σύνδεση στο πρόγραμμα περιήγησης.

# Shown for a moment while a sign-in with a code asks for that code.
setup-fix-getting-code = Λήψη κωδικού σύνδεσης…

# Over the one-time code of a sign-in. The page opens with the button under it.
setup-fix-enter-code = Εισαγάγετε αυτόν τον κωδικό στη σελίδα:

# Button that opens the page that takes the code, in the browser.
setup-fix-open-page = Άνοιγμα σελίδας

# Headline when an install failed.
setup-fix-install-failed = Η εγκατάσταση δεν ολοκληρώθηκε.

# Primary install button.
setup-fix-install = Εγκατάσταση

# Primary install button when the program is there but too old.
setup-fix-update = Ενημέρωση

# Second install button. It says only how it differs from the first.
setup-fix-use-homebrew = Χρήση Homebrew

# Button, second choice beside Update for a Muse Code that Homebrew installed: runs the vendor's installer instead.
setup-fix-use-meta-installer = Χρήση του προγράμματος εγκατάστασης της Meta

# The same button for a Codex that Homebrew installed.
setup-fix-use-openai-installer = Χρήση του προγράμματος εγκατάστασης της OpenAI

# Under Claude Code's install button: whose installer runs and where it comes from.
setup-fix-says-install-claude-code = Εκτελεί το πρόγραμμα εγκατάστασης της Anthropic από το claude.ai

# Under Codex's install button.
setup-fix-says-install-codex = Εκτελεί το πρόγραμμα εγκατάστασης της OpenAI από το chatgpt.com

# Under Muse Code's install button.
setup-fix-says-install-muse = Εκτελεί το πρόγραμμα εγκατάστασης της Meta από το dev.meta.ai

# Tooltip of the Homebrew button. $cask is the cask it installs.
setup-fix-says-install-homebrew = Εκτελεί το cask { $cask } του Homebrew

# Under a sign-in button. $harness is Claude Code or Codex.
setup-fix-says-sign-in-harness = Ανοίγει τη σύνδεση του { $harness } στον browser σας

# Under Muse Code's sign-in button.
setup-fix-says-sign-in-muse = Εμφανίζει έναν κωδικό που εισάγετε στη σελίδα της Meta

# Where no install button is offered. $harness is Claude Code, Codex or Muse Code.
setup-fix-guide = Υπάρχουν διάφοροι τρόποι εγκατάστασης του { $harness }. Ακολουθήστε τον οδηγό και το Concierge θα συνεχίσει μόλις γίνει η εγκατάσταση.

# The same when the program is there but too old. $harness is its name.
setup-fix-guide-update = Ενημερώστε το { $harness } με τον τρόπο που το εγκαταστήσατε. Ο οδηγός δείχνει τους τρόπους και το Concierge θα συνεχίσει μόλις γίνει η ενημέρωση.

# Button that opens the setup guide in the browser.
setup-fix-open-guide = Άνοιγμα του οδηγού εγκατάστασης

# Primary sign-in button.
setup-fix-sign-in = Σύνδεση

# Second sign-in button for Claude Code.
setup-fix-use-console = Χρήση λογαριασμού Console

# Tooltip on that button.
setup-fix-use-console-tip = Χρησιμοποιεί λογαριασμό Anthropic Console, όχι συνδρομή

# Headline when signing in failed.
setup-fix-sign-in-failed = Η σύνδεση δεν ολοκληρώθηκε. Δοκιμάστε ξανά.

# Button that stops a running install.
setup-fix-stop = Διακοπή

# Button that cancels a running sign-in.
setup-fix-cancel = Άκυρο

# Button that closes the output of a run.
setup-fix-hide-details = Απόκρυψη λεπτομερειών

# Button that opens the output of a run.
setup-fix-show-details = Εμφάνιση λεπτομερειών

# Under a sign-in that runs in the browser. The command shows below it.
setup-fix-browser-didnt-open = Δεν άνοιξε το πρόγραμμα περιήγησης; Εκτελέστε αυτό σε τερματικό:

# Over the command of a failed run.
setup-fix-or-run-in-terminal = Ή εκτελέστε το σε τερματικό:

# Shown in an output box with no lines.
setup-fix-nothing-printed = Δεν έχει εμφανιστεί τίποτα ακόμα.

# The keys that stop Computer use on Linux, before the desktop names its own. Shown inside a sentence.
setup-kill-switch-default-linux = Ctrl+Alt+Shift+Esc, εκτός αν το αλλάξατε

# The keys that stop Computer use on macOS. Shown inside a sentence.
# Same as English.
setup-kill-switch-default-macos = Control-Option-Shift-Escape

# Title of the Computer use consent prompt. $agent is Claude or Codex.
setup-computer-use-question = Να επιτρέψετε στον { $agent } να χρησιμοποιήσει τον υπολογιστή σας;

# Body of the consent prompt. $title is the Task's title, $agent is Claude or Codex.
setup-computer-use-body = Η εργασία «{ $title }» ζητά Χρήση υπολογιστή. Μέχρι να τελειώσει αυτός ο γύρος, ο { $agent } βλέπει την οθόνη σας και μετακινεί τον δείκτη, κάνει κλικ και πληκτρολογεί στις εφαρμογές σας.

# The overlay's line while Computer use runs. $agent is Claude or Codex, $title the Task's title.
setup-computer-use-overlay-line = Ο { $agent } χρησιμοποιεί τον υπολογιστή σας για την εργασία «{ $title }»

# Under the consent prompt. $kill_switch names the keys that stop it.
setup-computer-use-bar-note = Μια γραμμή παραμένει στο πάνω μέρος της οθόνης σε όλη τη διάρκεια. Το κουμπί Διακοπή της τη σταματά, όπως και το { $kill_switch }.

# Button on the consent prompt.
setup-computer-use-deny = Να μην επιτραπεί

# Button on the consent prompt.
setup-computer-use-allow = Να επιτραπεί για αυτόν τον γύρο

# Hint on the overlay. $kill_switch names the keys that stop it.
setup-computer-use-overlay-hint = Η Διακοπή τη σταματά, όπως και το { $kill_switch }.

# Button on the overlay that stops Computer use. Keep it short.
setup-computer-use-stop = Διακοπή
