## Repository › Issues: which Linear and Kaneo issues belong to a repository.

# The Linear section's title: the product's name, never translated.
# Same as English.
issue-links-linear = Linear

# The Kaneo section's title: the product's name, never translated.
# Same as English.
issue-links-kaneo = Kaneo

# Button beside a section's title: opens a search dialog that adds a link.
issue-links-add = Aggiungi

# Button on a link's row: the repository stops taking issues from it.
issue-links-remove = Rimuovi

# The Linear section when nothing is linked.
issue-links-everything-linear = Tutte le issue di ogni account Linear connesso.

# The Kaneo section when nothing is linked.
issue-links-everything-kaneo = Tutte le issue di ogni account Kaneo connesso.

# The Linear section when no Linear account is connected, beside a button that opens Integrations.
issue-links-unconnected-linear = Nessun account Linear è connesso.

# The Kaneo section when no Kaneo account is connected, beside a button that opens Integrations.
issue-links-unconnected-kaneo = Nessun account Kaneo è connesso.

# Under the links when the repository's settings file names them. The part in backticks is a file name.
issue-links-from-file = Dal `settings.toml` di questo repository.

# Under the links the user picked, which count instead of what the repository's settings file names, if anything. The part in backticks is a file name.
issue-links-over-file = La tua scelta, al posto del `settings.toml` di questo repository.

# Button beside the line above: drops the user's own choice, so the file's list counts again. A file name, so no backticks.
issue-links-use-file = Usa settings.toml

# Under both sections, when this Machine is in a Fleet: every Machine of it has the same links.
issue-links-shared = Condivisi con la tua flotta.

# Under both sections, in a Fleet, for a repository with no git remote.
issue-links-only-here = Questo repository non ha un remoto, quindi i suoi collegamenti restano su questa macchina.

# Under a link that no connected account has any more.
issue-links-missing = Non è negli account connessi qui. Non porta nessuna issue.

# Under a linked Linear project's name: what it is, and its organization.
issue-links-project-of = Progetto · { $organization }

# Under a linked Linear team's name: what it is, and its organization.
# Same as English.
issue-links-team-of = Team · { $organization }

# Under a linked Linear project's name while its organization isn't known.
issue-links-project = Progetto

# Under a linked Linear team's name while its organization isn't known.
# Same as English.
issue-links-team = Team

# Under a Linear project that the settings file narrows to some teams. $about is its kind and its organization, such as Project · Acme. $teams is a list of team keys.
issue-links-in-teams = { $about } · solo { $teams }

issue-links-count = { $count ->
        [one] { $count } collegamento
        [many] { $count } collegamenti
       *[other] { $count } collegamenti
    }

# Under a linked Kaneo project's name: the prefix of its issue keys, and its organization.
issue-links-kaneo-project-of = { $key } · { $organization }

# The name of a linked project when nothing says what it is called.
issue-links-unknown-project = Progetto sconosciuto

# The name of a linked Linear team when nothing says what it is called.
issue-links-unknown-team = Team sconosciuto

# The dialog's search field for Linear.
issue-links-search-linear = Cerca team e progetti Linear

# The dialog's search field for Kaneo.
issue-links-search-kaneo = Cerca progetti Kaneo

# The dialog's list when nothing matches the search.
issue-links-nothing-typed = Nessun risultato per la ricerca.

# The dialog's list when the connected Linear accounts have nothing in them.
issue-links-nothing-linear = Nessun team o progetto Linear da aggiungere.

# The dialog's list when the connected Kaneo accounts have nothing in them.
issue-links-nothing-kaneo = Nessun progetto Kaneo da aggiungere.

# One account's teams and projects couldn't be read. $reason is a whole sentence, or `issue-links-reconnect`.
issue-links-unread = Impossibile leggere { $account }: { $reason }

# The reason in the message above when the account's sign-in no longer works. Integrations is a Settings page.
issue-links-reconnect = Ricollega l’account in { settings-pane-integrations }.

# Under the dialog's list when Linear gave as many projects as it gives at once.
issue-links-cut-short = Sono elencati solo i primi 250 progetti Linear.

# A section whose saved choice is damaged on this Machine, beside the Use settings.toml button, the one thing that replaces it.
issue-links-unreadable = Non è possibile leggere la scelta fatta per questo repository, quindi qui non riceve issue.

# Under a link that is a key several Kaneo projects have. The Add button is at the top of the section.
issue-links-ambiguous = Più progetti Kaneo hanno questa chiave, quindi non porta nessuna issue. Aggiungi quello che intendi.

# What a screen reader calls the Add button of the Linear section.
issue-links-add-linear = Aggiungi un team o un progetto Linear

# What a screen reader calls the Add button of the Kaneo section.
issue-links-add-kaneo = Aggiungi un progetto Kaneo

# What a screen reader calls the Use settings.toml button of the Linear section.
issue-links-use-file-linear = Usa settings.toml per Linear

# What a screen reader calls the Use settings.toml button of the Kaneo section.
issue-links-use-file-kaneo = Usa settings.toml per Kaneo

# What a screen reader calls a link's Remove button. $name is a team or project.
issue-links-remove-named = Rimuovi { $name }

# The same when more is known. $about is its kind and its organization, such as Team · Acme.
issue-links-remove-of = Rimuovi { $name }, { $about }

# What a screen reader calls a row of the dialog: a team or project, then its kind and its organization.
issue-links-choice = { $name }, { $about }

# The same for one that is linked already, which the row shows with a check.
issue-links-choice-linked = { $name }, { $about }, già aggiunto

# Under a section's links that were picked before the repository had a git remote, beside the Share button.
issue-links-this-clone = Solo questo clone usa questi collegamenti. Sono stati scelti prima che il repository avesse un remoto.

# Button beside the line above: gives those links to every clone of the repository and to the whole Fleet.
issue-links-share = Condividi

# What a screen reader calls the Share button. $tracker is Linear or Kaneo.
issue-links-share-of = Condividi i collegamenti di { $tracker }
