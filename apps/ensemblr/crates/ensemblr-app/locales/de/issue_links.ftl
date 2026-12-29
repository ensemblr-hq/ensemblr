## Repository › Issues: which Linear and Kaneo issues belong to a repository.

# The Linear section's title: the product's name, never translated.
# Same as English.
issue-links-linear = Linear

# The Kaneo section's title: the product's name, never translated.
# Same as English.
issue-links-kaneo = Kaneo

# Button beside a section's title: opens a search dialog that adds a link.
issue-links-add = Hinzufügen

# Button on a link's row: the repository stops taking issues from it.
issue-links-remove = Entfernen

# The Linear section when nothing is linked.
issue-links-everything-linear = Das Backlog zeigt alle Linear-Issues. Übernahmen nehmen keine.

# The Kaneo section when nothing is linked.
issue-links-everything-kaneo = Das Backlog zeigt alle Kaneo-Issues. Übernahmen nehmen keine.

# The Linear section when no Linear account is connected, beside a button that opens Integrations.
issue-links-unconnected-linear = Kein Linear-Konto ist verbunden.

# The Kaneo section when no Kaneo account is connected, beside a button that opens Integrations.
issue-links-unconnected-kaneo = Kein Kaneo-Konto ist verbunden.

# Under the links when the repository's settings file names them. The part in backticks is a file name.
issue-links-from-file = Aus `settings.toml`, gilt für alle, die dieses Repository nutzen. Eine Änderung hier legt Ihre eigene { $tracker }-Liste an und lässt die Datei, wie sie ist.

# Under the links the user picked, which count instead of what the repository's settings file names, if anything. The part in backticks is a file name.
issue-links-over-file = Ihre eigene Liste, auf allen Ihren Rechnern. `settings.toml` wird nicht genutzt.

# Button beside the line above: drops the user's own choice, so the file's list counts again. A file name, so no backticks.
issue-links-use-file = settings.toml verwenden

# Under a link that no connected account has any more.
issue-links-missing = In den hier verbundenen Konten nicht gefunden. Von dort kommen keine Issues.

# Under a linked Linear project's name: what it is, and its organization.
issue-links-project-of = Projekt · { $organization }

# Under a linked Linear team's name: what it is, and its organization.
# Same as English.
issue-links-team-of = Team · { $organization }

# Under a linked Linear project's name while its organization isn't known.
issue-links-project = Projekt

# Under a linked Linear team's name while its organization isn't known.
# Same as English.
issue-links-team = Team

# Under a Linear project that the settings file narrows to some teams. $about is its kind and its organization, such as Project · Acme. $teams is a list of team keys.
issue-links-in-teams = { $about } · nur { $teams }

issue-links-count = { $count ->
        [one] { $count } Zuordnung
       *[other] { $count } Zuordnungen
    }

# Under a linked Kaneo project's name: the prefix of its issue keys, and its organization.
issue-links-kaneo-project-of = { $key } · { $organization }

# The name of a linked project when nothing says what it is called.
issue-links-unknown-project = Unbekanntes Projekt

# The name of a linked Linear team when nothing says what it is called.
issue-links-unknown-team = Unbekanntes Team

# The dialog's search field for Linear.
issue-links-search-linear = Linear-Teams und -Projekte suchen

# The dialog's search field for Kaneo.
issue-links-search-kaneo = Kaneo-Projekte suchen

# The dialog's list when nothing matches the search.
issue-links-nothing-typed = Kein Treffer für Ihre Suche.

# The dialog's list when the connected Linear accounts have nothing in them.
issue-links-nothing-linear = Keine Linear-Teams oder -Projekte zum Hinzufügen.

# The dialog's list when the connected Kaneo accounts have nothing in them.
issue-links-nothing-kaneo = Keine Kaneo-Projekte zum Hinzufügen.

# One account's teams and projects couldn't be read. $reason is a whole sentence, or `issue-links-reconnect`.
issue-links-unread = { $account } konnte nicht gelesen werden: { $reason }

# The reason in the message above when the account's sign-in no longer works. Integrations is a Settings page.
issue-links-reconnect = Verbinden Sie das Konto unter { settings-pane-integrations } erneut.

# Under the dialog's list when Linear gave as many projects as it gives at once.
issue-links-cut-short = Nur die ersten 250 Linear-Projekte sind aufgeführt.

# A section whose saved choice is damaged on this Machine, beside the Use settings.toml button, the one thing that replaces it.
issue-links-unreadable = Die Auswahl für dieses Repository ist nicht lesbar, daher kommen hier keine Issues an.

# Under a link that is a key several Kaneo projects have. The Add button is at the top of the section.
issue-links-ambiguous = Mehrere Kaneo-Projekte haben diesen Schlüssel, daher kommen von dort keine Issues. Fügen Sie das gemeinte Projekt hinzu.

# What a screen reader calls the Add button of the Linear section.
issue-links-add-linear = Linear-Team oder -Projekt hinzufügen

# What a screen reader calls the Add button of the Kaneo section.
issue-links-add-kaneo = Kaneo-Projekt hinzufügen

# What a screen reader calls the Use settings.toml button of the Linear section.
issue-links-use-file-linear = settings.toml für Linear verwenden

# What a screen reader calls the Use settings.toml button of the Kaneo section.
issue-links-use-file-kaneo = settings.toml für Kaneo verwenden

# What a screen reader calls a link's Remove button. $name is a team or project.
issue-links-remove-named = { $name } entfernen

# The same when more is known. $about is its kind and its organization, such as Team · Acme.
issue-links-remove-of = { $name }, { $about }, entfernen

# What a screen reader calls a row of the dialog: a team or project, then its kind and its organization.
issue-links-choice = { $name }, { $about }

# The same for one that is linked already, which the row shows with a check.
issue-links-choice-linked = { $name }, { $about }, bereits hinzugefügt

# Under a section's links that were picked before the repository had a git remote, beside the Share button.
issue-links-this-clone = Ihre eigene Liste, nur für diesen Klon. `settings.toml` wird nicht genutzt.

# Button beside the line above: gives those links to every clone of the repository and to the whole Fleet.
issue-links-share = Teilen

# What a screen reader calls the Share button. $tracker is Linear or Kaneo.
issue-links-share-of = { $tracker }-Zuordnungen teilen
issue-links-over-file-here = Ihre eigene Liste, auf diesem Rechner. `settings.toml` wird nicht genutzt.
issue-links-remove-last-title = Letzte Verknüpfung entfernen?
issue-links-remove-last-body = Das Backlog zeigt dann alle { $tracker }-Issues, und Übernahmen nehmen keine aus { $tracker }.
issue-links-open-automations = Automatisierungen öffnen
issue-links-stopped = { $count ->
        [one] { $names } wurde gestoppt, weil sich die Issue-Verknüpfungen geändert haben.
       *[other] { $names } wurden gestoppt, weil sich ihre Issue-Verknüpfungen geändert haben.
    }
issue-links-share-tip = Diese Verknüpfungen an jeden Klon dieses Repositorys geben. Sie wurden gewählt, bevor es ein Git-Remote hatte.
issue-links-file-at = Diese Seite liest die Kopie in `{ $path }`, nicht die eines Workspace.
