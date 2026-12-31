## The sidebar's words: the nav, the rows' accessible names, the footer's health phrases, and the dialogs its rows open (phase 7, Builder B).

# The raised button at the top, and its menu's other two ways to add a Project (Open project… is [`OPEN_PROJECT`]).
sidebar-new-project = Νέο έργο
# Open repository: clones from GitHub, GitLab or any git address.
sidebar-open-hosted-project = Άνοιγμα αποθετηρίου…
# Quick start.
sidebar-quick-start = Γρήγορη εκκίνηση…
# The search button's tooltip.
sidebar-search = Αναζήτηση έργων και χώρων εργασίας
# The filter field's placeholder.
sidebar-filter-placeholder = Φιλτράρισμα έργων και χώρων
# The nav's rows.
sidebar-board = Πίνακας εργασιών
# History.
sidebar-history = Ιστορικό
# The Issues view, while a tracker account is connected.
# Same as English.
sidebar-issues = Ζητήματα
# Needs you.
sidebar-needs-you = Αναμονή για εσάς
# The pinned group's header.
sidebar-pinned = Καρφιτσωμένα
# The Projects' header, below the pinned group.
sidebar-projects = Έργα
# A Project header's + button's tooltip, naming the Project it adds to.
sidebar-new-in = Νέος χώρος εργασίας στο { $project }
# A row's menu button.
sidebar-row-menu = Περισσότερα
# The empty sidebar.
sidebar-no-projects = Δεν υπάρχουν ακόμη έργα.
# Its action.
sidebar-open-project = Άνοιγμα έργου
# New project's menu item that opens a folder.
sidebar-open-project-item = Άνοιγμα έργου…
# The folder picker's button.
sidebar-open-project-prompt = Άνοιγμα
# A filter that matches nothing.
sidebar-no-matches = Κανένα έργο ή χώρος εργασίας δεν ταιριάζει.
# The footer's help button.
sidebar-shortcuts = Συντομεύσεις πληκτρολογίου
# The rename dialog.
sidebar-rename-title = Μετονομασία χώρου εργασίας
# Its button.
sidebar-rename = Μετονομασία
# Its note: what follows the name.
sidebar-rename-note = Ένας κλάδος που δημιούργησε αυτός ο χώρος εργασίας ακολουθεί το νέο όνομα.
# The archive dialog's title.
sidebar-archive-title = Αρχειοθέτηση του { $name };
# Its body.
sidebar-archive-body = Το worktree του αφαιρείται· το Ιστορικό κρατά τη δουλειά του για επαναφορά. Τα αρχεία που αγνοεί το git διαγράφονται, εκτός από το .context και όσα καλύπτονται από τα «Αρχεία προς αντιγραφή».
# Its button.
sidebar-archive = Αρχειοθέτηση
# The delete dialog's title.
sidebar-delete-title = Διαγραφή του { $name };
# Its body.
sidebar-delete-body = Η αρχειοθετημένη δουλειά του, το worktree του και ο κλάδος που δημιούργησε χάνονται οριστικά.
# Its button.
sidebar-delete = Διαγραφή
# A Harness's name. Case: claude-code.
# Same as English.
sidebar-harness-claude-code = Claude Code
# A Harness's name. Case: codex.
# Same as English.
sidebar-harness-codex = Codex
# A Harness's name. Case: pi.
# Same as English.
sidebar-harness-pi = Pi
# Muse Code's name.
# Same as English.
sidebar-harness-muse = Muse Code
# A Harness's name. Case: fake.
sidebar-harness-fake = Ο πράκτορας δοκιμών
# What a mark says to a screen reader and in its tooltip. Case: idle.
sidebar-mark-name-idle = Αδρανές
# What a mark says to a screen reader and in its tooltip. Case: working.
sidebar-mark-name-working = Εργάζεται
# What a mark says to a screen reader and in its tooltip. Case: needs-approval.
sidebar-mark-name-needs-approval = Αναμονή για εσάς: έγκριση
# What a mark says to a screen reader and in its tooltip. Case: needs-answer.
sidebar-mark-name-needs-answer = Αναμονή για εσάς: μια ερώτηση
# What a mark says to a screen reader and in its tooltip. Case: needs-password.
sidebar-mark-name-needs-password = Αναμονή για εσάς: κωδικός πρόσβασης
# What a mark says to a screen reader and in its tooltip. Case: needs-review.
sidebar-mark-name-needs-review = Αναμονή για εσάς: σχέδιο προς αξιολόγηση
# What a mark says to a screen reader and in its tooltip. Case: needs-notification.
sidebar-mark-name-needs-notification = Αναμονή για εσάς: ένας πράκτορας άφησε μήνυμα
# What a mark says to a screen reader and in its tooltip. Case: finished.
sidebar-mark-name-finished = Ολοκληρώθηκε, μη αναγνωσμένο
# A Workspace mark's tooltip for a failed Session: its `session`'s name ahead of what `said` says.
sidebar-session-failed = { $session }: { $said }
# Where a Workspace's branch and pull request stand, in words.
# Same as English.
sidebar-git-name-number = { $forge ->
    [gitlab] Αίτημα συγχώνευσης !{ $number }
   *[other] Pull request #{ $number }
}
# What a Workspace's pull request is called before its number is known.
# Same as English.
sidebar-git-name-pull-request = { $forge ->
    [gitlab] Αίτημα συγχώνευσης
   *[other] Pull request
}
# Where a Workspace's branch and pull request stand, in words. Case: branch.
sidebar-git-name-branch = { $forge ->
    [gitlab] Δεν υπάρχει ακόμη αίτημα συγχώνευσης
   *[other] Δεν υπάρχει ακόμη pull request
}
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-draft = { $pr } · πρόχειρο
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-open = { $pr } ανοιχτό
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-checking = { $pr } ανοιχτό · έλεγχοι σε εξέλιξη
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-failing = { $pr } ανοιχτό · αποτυχία ελέγχων
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-conflicting = { $pr } ανοιχτό · σύγκρουση με τη βάση του
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-ready = { $pr } ανοιχτό · έτοιμο για merge
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-merged = { $pr } έγινε merge
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-closed = { $pr } κλειστό
# Where a Workspace's branch and pull request stand, in words. Case: done.
sidebar-git-name-done = Αρχειοθετημένο
# The footer's phrase and each popover line's. Case: ready.
sidebar-health-ready = Έτοιμο
# The footer's phrase and each popover line's. Case: checking.
sidebar-health-checking = Έλεγχος πρακτόρων
# The footer's phrase and each popover line's. Case: connecting.
sidebar-health-connecting = Σύνδεση
# The footer's phrase and each popover line's. Case: unreachable.
sidebar-health-unreachable = Το daemon δεν εκτελείται
# The footer's phrase and each popover line's. Case: incompatible.
sidebar-health-incompatible = Το daemon χρειάζεται επανεκκίνηση
# The footer's phrase and each popover line's. Case: no-agent.
sidebar-health-no-agent = Δεν υπάρχει εγκατεστημένος πράκτορας
# The footer's phrase and each popover line's.
sidebar-health-setup = Το { $setup } χρειάζεται διόρθωση
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-installed = Το { $harness } δεν είναι εγκατεστημένο
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-executable = Το { $harness } δεν μπορεί να εκτελεστεί
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-version-unreadable = Το { $harness } δεν έδωσε έκδοση
# The footer's phrase: the Harness is older than Ensemblr can run. harness: its name.
sidebar-health-harness-too-old = Το { $harness } είναι πολύ παλιό
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-signed-in = Το { $harness } δεν είναι συνδεδεμένο
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-no-models = Το { $harness } δεν προσφέρει μοντέλο
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-timed-out = Το { $harness } δεν απάντησε
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-models-unreadable = Τα μοντέλα του { $harness } δεν διαβάζονται
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-installed = Δεν είναι εγκατεστημένο
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-executable = Δεν εκτελείται
# A popover line's state for a Harness with a problem.
sidebar-line-state-version-unreadable = Δεν έδωσε έκδοση
# A Harness's state beside its name: older than Ensemblr can run.
sidebar-line-state-too-old = Πολύ παλιό
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-signed-in = Δεν είναι συνδεδεμένο
# A popover line's state for a Harness with a problem.
sidebar-line-state-no-models = Δεν προσφέρει μοντέλο
# A popover line's state for a Harness with a problem.
sidebar-line-state-timed-out = Δεν απάντησε
# A popover line's state for a Harness with a problem.
sidebar-line-state-models-unreadable = Τα μοντέλα δεν διαβάζονται
# What a popover line is about. Case: daemon.
# Same as English.
sidebar-line-daemon = Daemon
# A popover line's state, after its subject. Case: ready.
sidebar-line-state-ready = Έτοιμο
# A popover line's state, after its subject. Case: checking.
sidebar-line-state-checking = Έλεγχος
# A popover line's state, after its subject. Case: connecting.
sidebar-line-state-connecting = Σύνδεση
# A popover line's state, after its subject. Case: unreachable.
sidebar-line-state-unreachable = Δεν εκτελείται
# A popover line's state, after its subject. Case: incompatible.
sidebar-line-state-incompatible = Άλλη έκδοση
# A popover line's state, after its subject. Case: no-agent.
sidebar-line-state-no-agent = Κανένας εγκατεστημένος
# A popover line's state, after its subject. Case: setup.
sidebar-line-state-setup = Χρειάζεται διόρθωση
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script-port = Το { $script } εκτελείται στη θύρα :{ $port }
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script = Το { $script } εκτελείται
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-shell = Το { $command } εκτελείται στο { $shell }
