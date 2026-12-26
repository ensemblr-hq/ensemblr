## Repository › Issues: which Linear and Kaneo issues belong to a repository.

# The Linear section's title: the product's name, never translated.
# Same as English.
issue-links-linear = Linear

# The Kaneo section's title: the product's name, never translated.
# Same as English.
issue-links-kaneo = Kaneo

# Button beside a section's title: opens a search dialog that adds a link.
issue-links-add = 添加

# Button on a link's row: the repository stops taking issues from it.
issue-links-remove = 移除

# The Linear section when nothing is linked.
issue-links-everything-linear = 来自所有已连接 Linear 账户的全部事项。

# The Kaneo section when nothing is linked.
issue-links-everything-kaneo = 来自所有已连接 Kaneo 账户的全部事项。

# The Linear section when no Linear account is connected, beside a button that opens Integrations.
issue-links-unconnected-linear = 未连接 Linear 账户。

# The Kaneo section when no Kaneo account is connected, beside a button that opens Integrations.
issue-links-unconnected-kaneo = 未连接 Kaneo 账户。

# Under the links when the repository's settings file names them. The part in backticks is a file name.
issue-links-from-file = 来自此仓库的 `settings.toml`。

# Under the links the user picked, which count instead of what the repository's settings file names, if anything. The part in backticks is a file name.
issue-links-over-file = 这是你自己的选择，用来代替此仓库的 `settings.toml`。

# Button beside the line above: drops the user's own choice, so the file's list counts again. A file name, so no backticks.
issue-links-use-file = 使用 settings.toml

# Under both sections, when this Machine is in a Fleet: every Machine of it has the same links.
issue-links-shared = 与你的设备群共享。

# Under both sections, in a Fleet, for a repository with no git remote.
issue-links-only-here = 此仓库没有远程仓库，因此关联只保留在此计算机上。

# Under a link that no connected account has any more.
issue-links-missing = 在此处已连接的账户中找不到，不会接收任何事项。

# Under a linked Linear project's name: what it is, and its organization.
issue-links-project-of = 项目 · { $organization }

# Under a linked Linear team's name: what it is, and its organization.
issue-links-team-of = 团队 · { $organization }

# Under a linked Linear project's name while its organization isn't known.
issue-links-project = 项目

# Under a linked Linear team's name while its organization isn't known.
issue-links-team = 团队

# Under a Linear project that the settings file narrows to some teams. $about is its kind and its organization, such as Project · Acme. $teams is a list of team keys.
issue-links-in-teams = { $about } · 仅 { $teams }

issue-links-count = { $count } 个关联

# Under a linked Kaneo project's name: the prefix of its issue keys, and its organization.
issue-links-kaneo-project-of = { $key } · { $organization }

# The name of a linked project when nothing says what it is called.
issue-links-unknown-project = 未知项目

# The name of a linked Linear team when nothing says what it is called.
issue-links-unknown-team = 未知团队

# The dialog's search field for Linear.
issue-links-search-linear = 搜索 Linear 团队和项目

# The dialog's search field for Kaneo.
issue-links-search-kaneo = 搜索 Kaneo 项目

# The dialog's list when nothing matches the search.
issue-links-nothing-typed = 没有匹配的结果。

# The dialog's list when the connected Linear accounts have nothing in them.
issue-links-nothing-linear = 没有可添加的 Linear 团队或项目。

# The dialog's list when the connected Kaneo accounts have nothing in them.
issue-links-nothing-kaneo = 没有可添加的 Kaneo 项目。

# One account's teams and projects couldn't be read. $reason is a whole sentence, or `issue-links-reconnect`.
issue-links-unread = 无法读取 { $account }：{ $reason }

# The reason in the message above when the account's sign-in no longer works. Integrations is a Settings page.
issue-links-reconnect = 请在“{ settings-pane-integrations }”中重新连接。

# Under the dialog's list when Linear gave as many projects as it gives at once.
issue-links-cut-short = 仅列出前 250 个 Linear 项目。

# A section whose saved choice is damaged on this Machine, beside the Use settings.toml button, the one thing that replaces it.
issue-links-unreadable = 无法读取为此仓库所做的选择，因此这里不会接收任何事项。

# Under a link that is a key several Kaneo projects have. The Add button is at the top of the section.
issue-links-ambiguous = 多个 Kaneo 项目使用此键，因此不会接收任何事项。请添加你要的那个项目。

# What a screen reader calls the Add button of the Linear section.
issue-links-add-linear = 添加 Linear 团队或项目

# What a screen reader calls the Add button of the Kaneo section.
issue-links-add-kaneo = 添加 Kaneo 项目

# What a screen reader calls the Use settings.toml button of the Linear section.
issue-links-use-file-linear = 为 Linear 使用 settings.toml

# What a screen reader calls the Use settings.toml button of the Kaneo section.
issue-links-use-file-kaneo = 为 Kaneo 使用 settings.toml

# What a screen reader calls a link's Remove button. $name is a team or project.
issue-links-remove-named = 移除 { $name }

# The same when more is known. $about is its kind and its organization, such as Team · Acme.
issue-links-remove-of = 移除 { $name }，{ $about }

# What a screen reader calls a row of the dialog: a team or project, then its kind and its organization.
issue-links-choice = { $name }，{ $about }

# The same for one that is linked already, which the row shows with a check.
issue-links-choice-linked = { $name }，{ $about }，已添加

# Under a section's links that were picked before the repository had a git remote, beside the Share button.
issue-links-this-clone = 只有此克隆使用这些关联。它们是在仓库有远程仓库之前选择的。

# Button beside the line above: gives those links to every clone of the repository and to the whole Fleet.
issue-links-share = 共享

# What a screen reader calls the Share button. $tracker is Linear or Kaneo.
issue-links-share-of = 共享 { $tracker } 关联
