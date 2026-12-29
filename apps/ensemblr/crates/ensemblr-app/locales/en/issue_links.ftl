## Repository › Issues: which Linear and Kaneo issues belong to a repository.

# The Linear section's title: the product's name, never translated.
issue-links-linear = Linear

# The Kaneo section's title: the product's name, never translated.
issue-links-kaneo = Kaneo

# Button beside a section's title: opens a search dialog that adds a link.
issue-links-add = Add

# Button on a link's row: the repository stops taking issues from it.
issue-links-remove = Remove

# The Linear section when nothing is linked.
issue-links-everything-linear = The Backlog shows every Linear issue. Pickups take none.

# The Kaneo section when nothing is linked.
issue-links-everything-kaneo = The Backlog shows every Kaneo issue. Pickups take none.

# The Linear section when no Linear account is connected, beside a button that opens Integrations.
issue-links-unconnected-linear = No Linear account is connected.

# The Kaneo section when no Kaneo account is connected, beside a button that opens Integrations.
issue-links-unconnected-kaneo = No Kaneo account is connected.

# Over the links when the repository's settings file names them. The part in backticks is a file name, $tracker Linear or Kaneo.
issue-links-from-file = From `settings.toml`, shared with everyone who uses this repository. A change here makes your own { $tracker } list and leaves the file as it is.

# Under the links the user picked, which count instead of what the repository's settings file names, if anything. The part in backticks is a file name.
issue-links-over-file = Your own list, on all your Machines. `settings.toml` isn't used.
issue-links-over-file-here = Your own list, on this Machine. `settings.toml` isn't used.

# Button beside the line above: drops the user's own choice, so the file's list counts again. A file name, so no backticks.
issue-links-use-file = Use settings.toml

# Under both sections, when this Machine is in a Fleet: every Machine of it has the same links.

# Under both sections, in a Fleet, for a repository with no git remote.

# Under a link that no connected account has any more.
issue-links-missing = Not found in the accounts connected here. It takes no issues.

# Under a linked Linear project's name: what it is, and its organization.
issue-links-project-of = Project · { $organization }

# Under a linked Linear team's name: what it is, and its organization.
issue-links-team-of = Team · { $organization }

# Under a linked Linear project's name while its organization isn't known.
issue-links-project = Project

# Under a linked Linear team's name while its organization isn't known.
issue-links-team = Team

# Under a Linear project that the settings file narrows to some teams. $about is its kind and its organization, such as Project · Acme. $teams is a list of team keys.
issue-links-in-teams = { $about } · only { $teams }

# Button that opens a long list of linked teams and projects. $count is how many there are, at least 7.
issue-links-count = { $count ->
        [one] { $count } link
       *[other] { $count } links
    }

# Under a linked Kaneo project's name: the prefix of its issue keys, and its organization.
issue-links-kaneo-project-of = { $key } · { $organization }

# The name of a linked project when nothing says what it is called.
issue-links-unknown-project = Unknown project

# The name of a linked Linear team when nothing says what it is called.
issue-links-unknown-team = Unknown team

# The dialog's search field for Linear.
issue-links-search-linear = Search Linear teams and projects

# The dialog's search field for Kaneo.
issue-links-search-kaneo = Search Kaneo projects

# The dialog's list when nothing matches the search.
issue-links-nothing-typed = Nothing matches your search.

# The dialog's list when the connected Linear accounts have nothing in them.
issue-links-nothing-linear = No Linear teams or projects to add.

# The dialog's list when the connected Kaneo accounts have nothing in them.
issue-links-nothing-kaneo = No Kaneo projects to add.

# One account's teams and projects couldn't be read. $reason is a whole sentence, or `issue-links-reconnect`.
issue-links-unread = Couldn't read { $account }: { $reason }

# The reason in the message above when the account's sign-in no longer works. Integrations is a Settings page.
issue-links-reconnect = Reconnect it in { settings-pane-integrations }.

# Under the dialog's list when Linear gave as many projects as it gives at once.
issue-links-cut-short = Only the first 250 Linear projects are listed.

# A section whose saved choice is damaged on this Machine, beside the Use settings.toml button, the one thing that replaces it.
issue-links-unreadable = What was chosen for this repository can't be read, so it takes no issues here.

# Under a link that is a key several Kaneo projects have. The Add button is at the top of the section.
issue-links-ambiguous = Several Kaneo projects have this key, so it takes no issues. Add the one you mean.

# What a screen reader calls the Add button of the Linear section.
issue-links-add-linear = Add a Linear team or project

# What a screen reader calls the Add button of the Kaneo section.
issue-links-add-kaneo = Add a Kaneo project

# What a screen reader calls the Use settings.toml button of the Linear section.
issue-links-use-file-linear = Use settings.toml for Linear

# What a screen reader calls the Use settings.toml button of the Kaneo section.
issue-links-use-file-kaneo = Use settings.toml for Kaneo

# What a screen reader calls a link's Remove button. $name is a team or project.
issue-links-remove-named = Remove { $name }

# The same when more is known. $about is its kind and its organization, such as Team · Acme.
issue-links-remove-of = Remove { $name }, { $about }

# What a screen reader calls a row of the dialog: a team or project, then its kind and its organization.
issue-links-choice = { $name }, { $about }

# The same for one that is linked already, which the row shows with a check.
issue-links-choice-linked = { $name }, { $about }, already added

# Over links that were picked before the repository had a git remote, beside the Share button.
issue-links-this-clone = Your own list, for this clone only. `settings.toml` isn't used.

# Button beside the line above: gives those links to every clone of the repository and to the whole Fleet.
issue-links-share = Share

# What a screen reader calls the Share button. $tracker is Linear or Kaneo.
issue-links-share-of = Share the { $tracker } links
issue-links-remove-last-title = Remove the last link?
issue-links-remove-last-body = The Backlog will show every { $tracker } issue, and pickups will take none from { $tracker }.
issue-links-open-automations = Open Automations
issue-links-stopped = { $count ->
        [one] { $names } stopped, because its Issue links changed.
       *[other] { $names } stopped, because their Issue links changed.
    }
# The Share button's tooltip.
issue-links-share-tip = Give these links to every clone of this repository. They were picked before it had a git remote.
# Under the message that settings.toml can't be read at a line. $path is the repository's folder.
issue-links-file-at = This page reads the copy in `{ $path }`, not a Workspace's.
