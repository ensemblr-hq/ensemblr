## The Checks tab's words: the pull request and its pill, the sections.

# The Project's remote is on neither GitHub nor GitLab: the Checks tab's first line.
review-checks-no-forge = Δεν υπάρχει απομακρυσμένο αποθετήριο GitHub ή GitLab: τίποτα για παρακολούθηση

# The tab is on its way.
review-checks-loading = Ρωτάμε { $forge ->
    [github] το GitHub
    [gitlab] το GitLab
   *[other] την πλατφόρμα
}…

# The title field.
review-checks-title-placeholder = Τίτλος

# The description field.
review-checks-body-placeholder = Περιγραφή

# The buttons.
review-checks-create-pr = { $forge ->
    [gitlab] Δημιουργία MR
   *[other] Δημιουργία PR
}

# The open pull request, with the editor's words.
review-checks-update-pr = { $forge ->
    [gitlab] Ενημέρωση αιτήματος συγχώνευσης
   *[other] Ενημέρωση pull request
}

# Out of draft.
review-checks-mark-ready = Σήμανση ως έτοιμο

# The merge dialog.
# Same as English.
review-checks-merge = Merge

# The failing checks, to the agent: the band says they fail beside it.
review-checks-fix = Διόρθωση

# The conflicts, to the agent.
review-checks-resolve = Επίλυση συγκρούσεων

# Ask GitHub now.
review-checks-refresh = Ανανέωση

# When the forge last answered; $ago is a time such as "2 min ago".
review-checks-updated = Ενημερώθηκε { $ago }

# The same place while the forge is being asked.
review-checks-updating = Ενημέρωση…

# The same place on neither GitHub nor GitLab, or when neither ever answered.
review-checks-nothing = Δεν υπάρχουν έλεγχοι εδώ

review-checks-edit-pr = Επεξεργασία τίτλου και περιγραφής

# The pull request on its forge, as a tooltip and as a menu row. $forge is github, gitlab or other.
review-checks-open-on-forge = Άνοιγμα { $forge ->
    [github] στο GitHub
    [gitlab] στο GitLab
   *[other] στην πλατφόρμα
}

# The pull request's tooltip: its state, then the way to its forge. $state is the state in words, $forge is github, gitlab or other.
review-checks-state-open-on-forge = { $state } · Άνοιγμα { $forge ->
    [github] στο GitHub
    [gitlab] στο GitLab
   *[other] στην πλατφόρμα
}

# The status band's menu of the actions its button doesn't show.
review-checks-more-actions = Περισσότερα

# The band's button and its menu's row for Update pull request.
review-checks-short-update-pr = { $forge ->
    [gitlab] Ενημέρωση MR
   *[other] Ενημέρωση PR
}

# The spinner in the action's place while the Workspace's agents work.
review-checks-agents-working = Οι πράκτορες δουλεύουν: το merge περιμένει

# A merged PR's first action (ADR 0156).
review-checks-continue = Συνέχεια

# Continue, in its tooltip.
review-checks-continue-tip = Συνεχίστε να δουλεύετε εδώ, σε νέο κλάδο από την ενημερωμένη βάση

# The comments, to the chat.
review-checks-add-all = Προσθήκη όλων στη συνομιλία

# Push.
# Same as English.
review-checks-push = Push

# Commit and push.
review-checks-commit-push = Commit και push

# The deployment preview.
review-checks-preview = Προεπισκόπηση

# The preview's link.
review-checks-open-preview = Άνοιγμα προεπισκόπησης

# The new todo's field.
review-checks-todo-placeholder = Προσθήκη todo

# A todo's toggle, while it isn't done.
review-checks-todo-done = Σήμανση ως ολοκληρωμένο

# A todo's toggle, once it is done.
review-checks-todo-undone = Σήμανση ως μη ολοκληρωμένο

# A todo's remove button.
review-checks-remove-todo = Αφαίρεση

# An outdated comment's pill.
review-checks-outdated = Παλιό

# A resolved thread's pill.
review-checks-resolved = Επιλύθηκε

# A pull request's pill: draft.
review-checks-pill-draft = Πρόχειρο

# A pull request's pill: open.
review-checks-pill-open = Ανοιχτό

# A pull request's pill: checking.
review-checks-pill-checking = Έλεγχοι σε εξέλιξη

# A pull request's pill: failing.
review-checks-pill-failing = Αποτυχία ελέγχων

# A pull request's pill: conflicting.
review-checks-pill-conflicting = Συγκρούσεις

# A pull request's pill: ready.
review-checks-pill-ready = Έτοιμο για merge

# A pull request's pill: merged.
review-checks-pill-merged = Έγινε merge

# A pull request's pill: closed.
review-checks-pill-closed = Κλειστό

# The band's words over what is left: uncommitted.
review-checks-band-uncommitted = Αλλαγές χωρίς commit

# The band's words over what is left: unpushed.
review-checks-band-unpushed = Αλλαγές χωρίς push

# The band's words over what is left: conflicts.
review-checks-band-conflicts = Συγκρούσεις

# A Checks section's heading: checks.
review-checks-section-checks = Έλεγχοι

# A Checks section's heading: comments.
review-checks-section-comments = Σχόλια

# A Checks section's heading: todos.
review-checks-section-todos = Τα todo σας

# A Checks section's heading: branch.
review-checks-section-branch = Κατάσταση git

# A Checks section's heading: conflicts.
review-checks-section-conflicts = Συγκρούσεις

# What an empty Checks section says: checks.
review-checks-empty-checks = { $forge ->
    [github] Το GitHub δεν αναφέρει ελέγχους για αυτό το pull request.
    [gitlab] Το GitLab δεν αναφέρει εργασίες pipeline για αυτό το αίτημα συγχώνευσης.
   *[other] Η πλατφόρμα δεν αναφέρει ελέγχους για αυτό το pull request.
}

# What an empty Checks section says: comments.
review-checks-empty-comments = Κανένα σχόλιο ακόμη. Κάντε κλικ στον αριθμό μιας γραμμής σε ένα diff για να αφήσετε ένα.

# What an empty Checks section says: todos.
review-checks-empty-todos = Τίποτα προς πράξη.

# What an empty Checks section says: conflicts.
review-checks-empty-conflicts = Δεν υπάρχουν συγκρούσεις.

# A check's state in words: pass.
review-checks-state-pass = Επιτυχία

# A check's state in words: fail.
review-checks-state-fail = Αποτυχία

# A check's state in words: pending.
review-checks-state-pending = Σε εξέλιξη

# A check's state in words: skipped.
review-checks-state-skipped = Παραλείφθηκε

# A check's state in words: it failed but is allowed to fail (a GitLab job with allow_failure).
review-checks-state-warning = Απέτυχε, επιτρέπεται η αποτυχία

# A check's state in words: it waits for someone to start it (a GitLab manual job).
review-checks-state-manual = Αναμονή εκκίνησης

# A check's state in words: cancelled.
review-checks-state-cancelled = Ακυρώθηκε

# The Checks tally, one part: how many checks fail. Parts are joined with ' · '.
review-checks-tally-failing = { $count } αποτυγχάνουν

# The Checks tally, one part: how many checks are running.
review-checks-tally-running = { $count } σε εξέλιξη

# The Checks tally, one part: how many checks passed.
review-checks-tally-passed = { $count } πέτυχαν

# The Checks tally, one part: how many checks were skipped.
review-checks-tally-skipped = { $count } παραλείφθηκαν

# The Checks tally, one part: how many checks failed but are allowed to (GitLab).
review-checks-tally-warning = { $count } με επιτρεπτή αποτυχία

# The Checks tally, one part: how many checks wait for someone to start them (GitLab manual jobs).
review-checks-tally-manual = { $count } χειροκίνητοι

# A check row's accessible name. $name is the check, $state its state in words.
review-checks-check-label = { $name }: { $state }

# The pull request's branches line. $number is the pull request number, $head and $base are branch names.
# Same as English.
review-checks-branches = { $forge ->
    [gitlab] !{ $number } · { $head } → { $base }
   *[other] #{ $number } · { $head } → { $base }
}

# The Checks tab when GitHub couldn't be asked: gh isn't installed. $since says since when, such as '4 min ago'.
review-checks-refresh-failed-unavailable = { $forge ->
    [gitlab] Δεν μπορεί να ερωτηθεί το GitLab: το CLI του GitLab, glab, δεν είναι εγκατεστημένο ή δεν ξεκινά. Η πρώτη αποτυχία έγινε { $since }· όσα εμφανίζονται μπορεί να είναι παλιά.
   *[other] Δεν μπορεί να ερωτηθεί το GitHub: το CLI του GitHub, gh, δεν είναι εγκατεστημένο ή δεν ξεκινά. Η πρώτη αποτυχία έγινε { $since }· όσα εμφανίζονται μπορεί να είναι παλιά.
}

# The Checks tab when GitHub couldn't be asked: gh isn't signed in. $since says since when.
review-checks-refresh-failed-not-authenticated = { $forge ->
    [gitlab] Δεν μπορεί να ερωτηθεί το GitLab: το glab δεν είναι συνδεδεμένο· εκτελέστε την παρακάτω εντολή. Η πρώτη αποτυχία έγινε { $since }· όσα εμφανίζονται μπορεί να είναι παλιά.
   *[other] Δεν μπορεί να ερωτηθεί το GitHub: το gh δεν είναι συνδεδεμένο· εκτελέστε την παρακάτω εντολή. Η πρώτη αποτυχία έγινε { $since }· όσα εμφανίζονται μπορεί να είναι παλιά.
}

# The Checks tab when GitHub couldn't be asked: rate limited. $since says since when.
review-checks-refresh-failed-rate-limited = { $forge ->
    [gitlab] Δεν μπορεί να ερωτηθεί το GitLab: το GitLab περιορίζει τα αιτήματα. Η πρώτη αποτυχία έγινε { $since }· όσα εμφανίζονται μπορεί να είναι παλιά.
   *[other] Δεν μπορεί να ερωτηθεί το GitHub: το GitHub περιορίζει τα αιτήματα. Η πρώτη αποτυχία έγινε { $since }· όσα εμφανίζονται μπορεί να είναι παλιά.
}

# The Checks tab when GitHub couldn't be asked: gh failed. $since says since when.
review-checks-refresh-failed-failed = { $forge ->
    [gitlab] Δεν μπορεί να ερωτηθεί το GitLab: το glab απέτυχε και το αρχείο καταγραφής του Ensemblr λέει γιατί. Η πρώτη αποτυχία έγινε { $since }· όσα εμφανίζονται μπορεί να είναι παλιά.
   *[other] Δεν μπορεί να ερωτηθεί το GitHub: το gh απέτυχε και το αρχείο καταγραφής του Ensemblr λέει γιατί. Η πρώτη αποτυχία έγινε { $since }· όσα εμφανίζονται μπορεί να είναι παλιά.
}

# The preview chip's tooltip when the link is Vercel's.
review-checks-open-vercel-preview = Άνοιγμα προεπισκόπησης Vercel

# The preview chip's tooltip when the link is Netlify's.
review-checks-open-netlify-preview = Άνοιγμα προεπισκόπησης Netlify

# A row of the band's overflow menu: create a pull request. Keep it short.
review-checks-menu-create-pr = { $forge ->
    [gitlab] Δημιουργία MR
   *[other] Δημιουργία PR
}

# A row of the band's overflow menu: create a draft pull request. Keep it short.
review-checks-menu-create-draft-pr = { $forge ->
    [gitlab] Δημιουργία πρόχειρου MR…
   *[other] Δημιουργία πρόχειρου PR…
}

# A row of the band's overflow menu: create the pull request on its forge's site. Keep it short. $forge is github, gitlab or other.
review-checks-menu-create-pr-on-forge = { $forge ->
    [github] Δημιουργία PR στο GitHub
    [gitlab] Δημιουργία MR στο GitLab
   *[other] Δημιουργία PR στην πλατφόρμα
}

# The branch facts: nothing is uncommitted.
review-checks-uncommitted-none = Τίποτα χωρίς commit

# The branch facts: how many files are uncommitted.
review-checks-uncommitted = { $count ->
    [one] { $count } αρχείο χωρίς commit
   *[other] { $count } αρχεία χωρίς commit
}

# The merge summary when files conflict. $count is how many.
review-checks-merge-blocked-conflicts = { $count ->
    [one] Το merge εμποδίζεται από { $count } αρχείο με συγκρούσεις
   *[other] Το merge εμποδίζεται από { $count } αρχεία με συγκρούσεις
}

# The merge summary when checks fail. $count is how many.
review-checks-merge-blocked-failing = { $count ->
    [one] Το merge εμποδίζεται από { $count } αποτυχημένο έλεγχο
   *[other] Το merge εμποδίζεται από { $count } αποτυχημένους ελέγχους
}

# The merge summary while checks run. $count is how many.
review-checks-merge-waiting = { $count ->
    [one] Αναμονή για { $count } έλεγχο σε εξέλιξη
   *[other] Αναμονή για { $count } ελέγχους σε εξέλιξη
}

# The merge summary when nothing blocks. $count is the commits ahead, $base the base branch.
review-checks-merge-merges = { $count ->
    [one] Merge { $count } commit
   *[other] Merge { $count } commits
} στον { $base }

# One item of the merge summary's second line: open todos. The items are joined with ' · ' and the first letter of the line is capitalised.
review-checks-merge-open-todos = { $count ->
    [one] { $count } ανοιχτό todo
   *[other] { $count } ανοιχτά todo
}

# One item of the merge summary's second line: unresolved comments.
review-checks-merge-unresolved-comments = { $count ->
    [one] { $count } ανοιχτό σχόλιο
   *[other] { $count } ανοιχτά σχόλια
}

# The branch facts: the branch was never pushed.
review-checks-unpushed-never = Δεν έχει γίνει ακόμη push

# The branch facts: nothing to push. $upstream is the upstream branch.
review-checks-unpushed-up-to-date = Ενημερωμένο με το { $upstream }

# The branch facts: commits not pushed. $count is how many, $upstream the upstream branch.
review-checks-unpushed = { $count ->
    [one] { $count } commit χωρίς push στο { $upstream }
   *[other] { $count } commits χωρίς push στο { $upstream }
}

# The branch against its base. $ahead and $behind are commit counts, $base is the base branch.
review-checks-against = { $ahead } μπροστά, { $behind } πίσω από τον { $base }

# A conflict's kind after its file: a merge or rebase is in progress.
review-checks-conflict-unmerged = Μη συγχωνευμένο

# A conflict's kind after its file: it conflicts with the base branch.
review-checks-conflict-with-base = Σύγκρουση με τη βάση

# Who wrote a comment: the user.
review-checks-author-you = Εσείς

# Who wrote a comment: an agent whose Session has no name.
review-checks-author-agent = Πράκτορας

# The Comments heading's count of unresolved threads.
review-checks-unresolved = { $count } ανοιχτά

# A fold's count row for checks that passed or were skipped.
review-checks-fold-passed = { $count } πέτυχαν ή παραλείφθηκαν

# A fold's count row for resolved threads.
review-checks-fold-resolved = { $count ->
    [one] { $count } επιλυμένο νήμα
   *[other] { $count } επιλυμένα νήματα
}

# A line under the Checks heading: the forge still shows the head from before a push, so these checks are the previous run's.
review-checks-previous-run = Από την προηγούμενη εκτέλεση. Η νέα εκτέλεση δεν έχει αναφερθεί ακόμη.

# The merge request's approvals: it has all it needs (GitLab).
review-checks-approvals-approved = Εγκρίθηκε

# The merge request's approvals: how many are missing (GitLab). $count is zero when GitLab says it isn't approved without counting.
review-checks-approvals-missing = { $count ->
    [0] Δεν έχει εγκριθεί ακόμη
    [one] Λείπει 1 έγκριση
   *[other] Λείπουν { $count } εγκρίσεις
}

# The merge request's approvals: GitLab didn't say how many are missing, so it is not known.
review-checks-approvals-unknown = Εγκρίσεις: άγνωστες

# What GitLab says of a merge request's merge: the source branch has to be rebased.
review-checks-detail-needs-rebase = GitLab: ο κλάδος χρειάζεται rebase

# What GitLab says of a merge request's merge: it is a draft.
review-checks-detail-draft = GitLab: είναι πρόχειρο

# What GitLab says of a merge request's merge: its pipeline runs.
review-checks-detail-checks-running = GitLab: το pipeline εκτελείται

# What GitLab says of a merge request's merge: the pipeline has to pass first.
review-checks-detail-checks-must-pass = GitLab: το pipeline πρέπει πρώτα να περάσει

# What GitLab says of a merge request's merge: it needs approvals.
review-checks-detail-not-approved = GitLab: απαιτούνται εγκρίσεις

# What GitLab says of a merge request's merge: a reviewer asked for changes.
review-checks-detail-changes-requested = GitLab: ένας αξιολογητής ζήτησε αλλαγές

# What GitLab says of a merge request's merge: discussions are unresolved.
review-checks-detail-discussions-unresolved = GitLab: υπάρχουν ανοιχτές συζητήσεις

# What GitLab says of a merge request's merge: a merge policy or an external check blocks it.
review-checks-detail-policy = GitLab: το μπλοκάρει ένας κανόνας merge ή ένας εξωτερικός έλεγχος

# What GitLab says of a merge request's merge: it conflicts with its target.
review-checks-detail-conflict = GitLab: συγκρούεται με τον κλάδο-στόχο του

# What GitLab says of a merge request's merge: it is still working it out.
review-checks-detail-checking = GitLab: ελέγχει ακόμη αν μπορεί να γίνει merge

# What GitLab says of a merge request's merge: it can merge.
review-checks-detail-mergeable = GitLab: μπορεί να γίνει merge

# What GitLab says of a merge request's merge, in a status this version doesn't know. $status is GitLab's own spelling.
review-checks-detail-other = Το GitLab λέει: { $status }
