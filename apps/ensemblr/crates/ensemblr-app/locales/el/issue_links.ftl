## Repository › Issues: which Linear and Kaneo issues belong to a repository.

# The Linear section's title: the product's name, never translated.
# Same as English.
issue-links-linear = Linear

# The Kaneo section's title: the product's name, never translated.
# Same as English.
issue-links-kaneo = Kaneo

# Button beside a section's title: opens a search dialog that adds a link.
issue-links-add = Προσθήκη

# Button on a link's row: the repository stops taking issues from it.
issue-links-remove = Αφαίρεση

# The Linear section when nothing is linked.
issue-links-everything-linear = Οι εκκρεμότητες δείχνουν όλα τα ζητήματα του Linear. Οι αναλήψεις δεν παίρνουν κανένα.

# The Kaneo section when nothing is linked.
issue-links-everything-kaneo = Οι εκκρεμότητες δείχνουν όλα τα ζητήματα του Kaneo. Οι αναλήψεις δεν παίρνουν κανένα.

# The Linear section when no Linear account is connected, beside a button that opens Integrations.
issue-links-unconnected-linear = Δεν έχει συνδεθεί λογαριασμός Linear.

# The Kaneo section when no Kaneo account is connected, beside a button that opens Integrations.
issue-links-unconnected-kaneo = Δεν έχει συνδεθεί λογαριασμός Kaneo.

# Under the links when the repository's settings file names them. The part in backticks is a file name.
issue-links-from-file = Από το `settings.toml`, κοινό για όλους όσοι χρησιμοποιούν αυτό το αποθετήριο. Μια αλλαγή εδώ δημιουργεί δική σας λίστα { $tracker } και αφήνει το αρχείο όπως είναι.

# Under the links the user picked, which count instead of what the repository's settings file names, if anything. The part in backticks is a file name.
issue-links-over-file = Η δική σας λίστα, σε όλα τα μηχανήματά σας. Το `settings.toml` δεν χρησιμοποιείται.

# Button beside the line above: drops the user's own choice, so the file's list counts again. A file name, so no backticks.
issue-links-use-file = Χρήση του settings.toml

# Under a link that no connected account has any more.
issue-links-missing = Δεν βρέθηκε στους λογαριασμούς που είναι συνδεδεμένοι εδώ. Δεν φέρνει ζητήματα.

# Under a linked Linear project's name: what it is, and its organization.
issue-links-project-of = Έργο · { $organization }

# Under a linked Linear team's name: what it is, and its organization.
issue-links-team-of = Ομάδα · { $organization }

# Under a linked Linear project's name while its organization isn't known.
issue-links-project = Έργο

# Under a linked Linear team's name while its organization isn't known.
issue-links-team = Ομάδα

# Under a Linear project that the settings file narrows to some teams. $about is its kind and its organization, such as Project · Acme. $teams is a list of team keys.
issue-links-in-teams = { $about } · μόνο { $teams }

issue-links-count = { $count ->
        [one] { $count } σύνδεση
       *[other] { $count } συνδέσεις
    }

# Under a linked Kaneo project's name: the prefix of its issue keys, and its organization.
issue-links-kaneo-project-of = { $key } · { $organization }

# The name of a linked project when nothing says what it is called.
issue-links-unknown-project = Άγνωστο έργο

# The name of a linked Linear team when nothing says what it is called.
issue-links-unknown-team = Άγνωστη ομάδα

# The dialog's search field for Linear.
issue-links-search-linear = Αναζήτηση ομάδων και έργων Linear

# The dialog's search field for Kaneo.
issue-links-search-kaneo = Αναζήτηση έργων Kaneo

# The dialog's list when nothing matches the search.
issue-links-nothing-typed = Τίποτα δεν ταιριάζει με την αναζήτησή σας.

# The dialog's list when the connected Linear accounts have nothing in them.
issue-links-nothing-linear = Δεν υπάρχουν ομάδες ή έργα Linear για προσθήκη.

# The dialog's list when the connected Kaneo accounts have nothing in them.
issue-links-nothing-kaneo = Δεν υπάρχουν έργα Kaneo για προσθήκη.

# One account's teams and projects couldn't be read. $reason is a whole sentence, or `issue-links-reconnect`.
issue-links-unread = Δεν ήταν δυνατή η ανάγνωση του { $account }: { $reason }

# The reason in the message above when the account's sign-in no longer works. Integrations is a Settings page.
issue-links-reconnect = Συνδέστε ξανά τον λογαριασμό στις { settings-pane-integrations }.

# Under the dialog's list when Linear gave as many projects as it gives at once.
issue-links-cut-short = Εμφανίζονται μόνο τα πρώτα 250 έργα Linear.

# A section whose saved choice is damaged on this Machine, beside the Use settings.toml button, the one thing that replaces it.
issue-links-unreadable = Η επιλογή για αυτό το αποθετήριο δεν διαβάζεται, οπότε δεν έρχονται ζητήματα εδώ.

# Under a link that is a key several Kaneo projects have. The Add button is at the top of the section.
issue-links-ambiguous = Πολλά έργα Kaneo έχουν αυτό το κλειδί, οπότε δεν φέρνει ζητήματα. Προσθέστε αυτό που εννοείτε.

# What a screen reader calls the Add button of the Linear section.
issue-links-add-linear = Προσθήκη ομάδας ή έργου Linear

# What a screen reader calls the Add button of the Kaneo section.
issue-links-add-kaneo = Προσθήκη έργου Kaneo

# What a screen reader calls the Use settings.toml button of the Linear section.
issue-links-use-file-linear = Χρήση του settings.toml για το Linear

# What a screen reader calls the Use settings.toml button of the Kaneo section.
issue-links-use-file-kaneo = Χρήση του settings.toml για το Kaneo

# What a screen reader calls a link's Remove button. $name is a team or project.
issue-links-remove-named = Αφαίρεση: { $name }

# The same when more is known. $about is its kind and its organization, such as Team · Acme.
issue-links-remove-of = Αφαίρεση: { $name }, { $about }

# What a screen reader calls a row of the dialog: a team or project, then its kind and its organization.
issue-links-choice = { $name }, { $about }

# The same for one that is linked already, which the row shows with a check.
issue-links-choice-linked = { $name }, { $about }, έχει ήδη προστεθεί

# Under a section's links that were picked before the repository had a git remote, beside the Share button.
issue-links-this-clone = Η δική σας λίστα, μόνο για αυτόν τον κλώνο. Το `settings.toml` δεν χρησιμοποιείται.

# Button beside the line above: gives those links to every clone of the repository and to the whole Fleet.
issue-links-share = Κοινή χρήση

# What a screen reader calls the Share button. $tracker is Linear or Kaneo.
issue-links-share-of = Κοινή χρήση των συνδέσεων του { $tracker }
issue-links-over-file-here = Η δική σας λίστα, σε αυτό το μηχάνημα. Το `settings.toml` δεν χρησιμοποιείται.
issue-links-remove-last-title = Αφαίρεση της τελευταίας σύνδεσης;
issue-links-remove-last-body = Οι εκκρεμότητες θα δείχνουν όλα τα ζητήματα του { $tracker } και οι αναλήψεις δεν θα παίρνουν κανένα.
issue-links-open-automations = Άνοιγμα Αυτοματισμών
issue-links-stopped = { $count ->
        [one] Το { $names } σταμάτησε, επειδή άλλαξαν οι συνδέσεις ζητημάτων του.
       *[other] Τα { $names } σταμάτησαν, επειδή άλλαξαν οι συνδέσεις ζητημάτων τους.
    }
issue-links-share-tip = Δώστε αυτές τις συνδέσεις σε κάθε κλώνο του αποθετηρίου. Επιλέχθηκαν προτού αποκτήσει git remote.
issue-links-file-at = Αυτή η σελίδα διαβάζει το αντίγραφο στο `{ $path }`, όχι κάποιου χώρου εργασίας.
