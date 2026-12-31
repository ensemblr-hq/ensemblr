## Install and Sign-in fixes: their buttons, the line under them, what a run in progress says and how a failure reads.

# The main button of an Install. Keep it short.
fixes-install = Εγκατάσταση

# The main button of an install, when the program is there but too old.
fixes-update = Ενημέρωση
# The main button of a Sign-in. Keep it short.
fixes-sign-in = Σύνδεση
# The main button of a Sign-in the user already has. Keep it short.
fixes-sign-in-again = Νέα σύνδεση
# The button of Claude Code's second way to sign in: an Anthropic Console account.
fixes-use-console = Χρήση λογαριασμού Console
# Ends a run. Keep it short.
fixes-stop = Διακοπή
# Starts a failed run again. Keep it short.
fixes-try-again = Νέα προσπάθεια
# Clears a failed run. Keep it short.
fixes-dismiss = Απόρριψη
# Opens the page the code goes to. Keep it short.
fixes-open-page = Άνοιγμα σελίδας
# Under a failure's last lines; a command in a terminal follows.
fixes-run-yourself = Ή εκτελέστε την σε τερματικό:
# Over a code to type on a page; the code follows.
fixes-code-head = Εισαγάγετε αυτόν τον κωδικό στη σελίδα:
# The empty output of a run that printed nothing yet.
fixes-no-output = Δεν υπάρχει ακόμη έξοδος.
# The account a Harness is signed in as, ahead of its name.
fixes-signed-in-as = Σύνδεση ως { $account }

# The button of a way that isn't the first. $from names the package manager or the place the daemon uses.
fixes-use-from = Χρήση του { $from }

# What a run says while it goes on: Git's installer is open in a window.
fixes-working-git-installer = Αναμονή για το πρόγραμμα εγκατάστασης του macOS. Ολοκληρώστε το στο παράθυρο που άνοιξε.
# What an install run says while it goes on.
fixes-working-installing = Εγκατάσταση…
# What an update of a program that is too old says while it goes on.
fixes-working-updating = Ενημέρωση…
# What a sign-in run says before the browser opens.
fixes-working-starting-sign-in = Έναρξη σύνδεσης…
# What a sign-in run says while it waits for the browser.
fixes-working-finish-signing-in = Ολοκληρώστε τη σύνδεση στον browser σας.
# The same, for a named program. $name is the Harness's name or GitHub.
fixes-working-finish-signing-in-to = Ολοκληρώστε τη σύνδεση στο { $name } στον browser σας.

# The line under a way's buttons: Git's install opens Apple's installer.
fixes-says-install-git = Ανοίγει το πρόγραμμα εγκατάστασης της Apple για τα Command Line Tools
# The line under a way's buttons: a forge's CLI through Homebrew. $forge is the forge: github, gitlab or other.
fixes-says-install-forge-homebrew = { $forge ->
    [gitlab] Εκτελεί τον τύπο glab του Homebrew
   *[other] Εκτελεί τον τύπο gh του Homebrew
}
# The line under a way's buttons: a forge's CLI from its releases. $forge is the forge: github, gitlab or other.
fixes-says-install-forge = { $forge ->
    [gitlab] Κατεβάζει το glab από τις εκδόσεις του GitLab και ελέγχει την υπογραφή του
   *[other] Κατεβάζει το gh από τις εκδόσεις του GitHub και ελέγχει την υπογραφή του
}
# The line under a way's buttons: a Harness through Homebrew. $cask is the cask's name.
fixes-says-install-harness-homebrew = Εκτελεί το cask { $cask } του Homebrew
# The line under a way's buttons: Codex's own installer.
fixes-says-install-codex = Εκτελεί το πρόγραμμα εγκατάστασης της OpenAI από το chatgpt.com
# What Install does for Muse Code: whose installer it runs, and from where.
fixes-says-install-muse = Εκτελεί το πρόγραμμα εγκατάστασης της Meta από το dev.meta.ai
# The line under a way's buttons: Claude Code's own installer.
fixes-says-install-claude-code = Εκτελεί το πρόγραμμα εγκατάστασης της Anthropic από το claude.ai
# The line under a way's buttons: another Harness's own installer. $harness is its name.
fixes-says-install-harness = Εκτελεί το πρόγραμμα εγκατάστασης του { $harness }
# The line under a way's buttons: a forge's CLI sign-in. $forge is the forge: github, gitlab or other.
fixes-says-sign-in-forge = { $forge ->
    [gitlab] Ανοίγει τη σύνδεση του GitLab CLI στο πρόγραμμα περιήγησής σας
   *[other] Ανοίγει τη σύνδεση του GitHub CLI στο πρόγραμμα περιήγησής σας
}
# The line under a way's buttons: Claude Code's Console sign-in.
fixes-says-sign-in-console = Χρησιμοποιεί λογαριασμό Anthropic Console, όχι συνδρομή
# The line under a way's buttons: a Harness's sign-in. $harness is its name.
fixes-says-sign-in-harness = Ανοίγει τη σύνδεση του { $harness } στον browser σας

# What Sign in does for Muse Code: a code shows here, and the user enters it on Meta's page.
fixes-says-sign-in-muse = Εμφανίζει έναν κωδικό που εισάγετε στη σελίδα της Meta

# The line over one GitLab host's sign-in command in Setup. $host is the host, such as gitlab.com.
fixes-sign-in-host = Σύνδεση στο { $host }
# The tooltip of Run in a terminal on a GitLab host's sign-in: glab asks how to sign in there, so Ensemblr never sees the token.
fixes-says-sign-in-terminal = Ανοίγει ένα τερματικό με πληκτρολογημένη τη σύνδεση του glab. Εκεί επιλέγετε πρόγραμμα περιήγησης, κωδικό ή token.
# Under a GitLab sign-in command while no Workspace is open to run it in.
fixes-terminal-needs-workspace = Αντιγράψτε την εντολή και εκτελέστε την στο δικό σας τερματικό ή ανοίξτε έναν χώρο εργασίας σε αυτόν τον υπολογιστή για να την εκτελέσετε εδώ.
