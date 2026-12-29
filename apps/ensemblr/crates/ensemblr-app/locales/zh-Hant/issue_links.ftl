## Repository › Issues: which Linear and Kaneo issues belong to a repository.

# The Linear section's title: the product's name, never translated.
# Same as English.
issue-links-linear = Linear

# The Kaneo section's title: the product's name, never translated.
# Same as English.
issue-links-kaneo = Kaneo

# Button beside a section's title: opens a search dialog that adds a link.
issue-links-add = 新增

# Button on a link's row: the repository stops taking issues from it.
issue-links-remove = 移除

# The Linear section when nothing is linked.
issue-links-everything-linear = 待處理顯示所有 Linear 議題。自動接手不處理任何議題。

# The Kaneo section when nothing is linked.
issue-links-everything-kaneo = 待處理顯示所有 Kaneo 議題。自動接手不處理任何議題。

# The Linear section when no Linear account is connected, beside a button that opens Integrations.
issue-links-unconnected-linear = 尚未連線 Linear 帳號。

# The Kaneo section when no Kaneo account is connected, beside a button that opens Integrations.
issue-links-unconnected-kaneo = 尚未連線 Kaneo 帳號。

# Under the links when the repository's settings file names them. The part in backticks is a file name.
issue-links-from-file = 來自 `settings.toml`，由使用此儲存庫的所有人共用。在此變更會產生你自己的 { $tracker } 清單，檔案維持不變。

# Under the links the user picked, which count instead of what the repository's settings file names, if anything. The part in backticks is a file name.
issue-links-over-file = 你自己的清單，用於你的所有裝置。不使用 `settings.toml`。

# Button beside the line above: drops the user's own choice, so the file's list counts again. A file name, so no backticks.
issue-links-use-file = 使用 settings.toml

# Under a link that no connected account has any more.
issue-links-missing = 在此處已連線的帳號中找不到，不會接收任何議題。

# Under a linked Linear project's name: what it is, and its organization.
issue-links-project-of = 專案 · { $organization }

# Under a linked Linear team's name: what it is, and its organization.
issue-links-team-of = 團隊 · { $organization }

# Under a linked Linear project's name while its organization isn't known.
issue-links-project = 專案

# Under a linked Linear team's name while its organization isn't known.
issue-links-team = 團隊

# Under a Linear project that the settings file narrows to some teams. $about is its kind and its organization, such as Project · Acme. $teams is a list of team keys.
issue-links-in-teams = { $about } · 僅 { $teams }

issue-links-count = { $count } 個連結

# Under a linked Kaneo project's name: the prefix of its issue keys, and its organization.
issue-links-kaneo-project-of = { $key } · { $organization }

# The name of a linked project when nothing says what it is called.
issue-links-unknown-project = 未知的專案

# The name of a linked Linear team when nothing says what it is called.
issue-links-unknown-team = 未知的團隊

# The dialog's search field for Linear.
issue-links-search-linear = 搜尋 Linear 團隊與專案

# The dialog's search field for Kaneo.
issue-links-search-kaneo = 搜尋 Kaneo 專案

# The dialog's list when nothing matches the search.
issue-links-nothing-typed = 沒有符合搜尋條件的項目。

# The dialog's list when the connected Linear accounts have nothing in them.
issue-links-nothing-linear = 沒有可新增的 Linear 團隊或專案。

# The dialog's list when the connected Kaneo accounts have nothing in them.
issue-links-nothing-kaneo = 沒有可新增的 Kaneo 專案。

# One account's teams and projects couldn't be read. $reason is a whole sentence, or `issue-links-reconnect`.
issue-links-unread = 無法讀取 { $account }：{ $reason }

# The reason in the message above when the account's sign-in no longer works. Integrations is a Settings page.
issue-links-reconnect = 請在「{ settings-pane-integrations }」中重新連線。

# Under the dialog's list when Linear gave as many projects as it gives at once.
issue-links-cut-short = 僅列出前 250 個 Linear 專案。

# A section whose saved choice is damaged on this Machine, beside the Use settings.toml button, the one thing that replaces it.
issue-links-unreadable = 無法讀取為此儲存庫所做的選擇，因此這裡不會接收任何議題。

# Under a link that is a key several Kaneo projects have. The Add button is at the top of the section.
issue-links-ambiguous = 多個 Kaneo 專案使用此鍵，因此不會接收任何議題。請新增你要的那個專案。

# What a screen reader calls the Add button of the Linear section.
issue-links-add-linear = 新增 Linear 團隊或專案

# What a screen reader calls the Add button of the Kaneo section.
issue-links-add-kaneo = 新增 Kaneo 專案

# What a screen reader calls the Use settings.toml button of the Linear section.
issue-links-use-file-linear = 為 Linear 使用 settings.toml

# What a screen reader calls the Use settings.toml button of the Kaneo section.
issue-links-use-file-kaneo = 為 Kaneo 使用 settings.toml

# What a screen reader calls a link's Remove button. $name is a team or project.
issue-links-remove-named = 移除 { $name }

# The same when more is known. $about is its kind and its organization, such as Team · Acme.
issue-links-remove-of = 移除 { $name }，{ $about }

# What a screen reader calls a row of the dialog: a team or project, then its kind and its organization.
issue-links-choice = { $name }，{ $about }

# The same for one that is linked already, which the row shows with a check.
issue-links-choice-linked = { $name }，{ $about }，已新增

# Under a section's links that were picked before the repository had a git remote, beside the Share button.
issue-links-this-clone = 你自己的清單，僅用於這份複本。不使用 `settings.toml`。

# Button beside the line above: gives those links to every clone of the repository and to the whole Fleet.
issue-links-share = 共用

# What a screen reader calls the Share button. $tracker is Linear or Kaneo.
issue-links-share-of = 共用 { $tracker } 連結
issue-links-over-file-here = 你自己的清單，僅在此裝置上。不使用 `settings.toml`。
issue-links-remove-last-title = 移除最後一個連結？
issue-links-remove-last-body = 待處理會顯示所有 { $tracker } 議題，自動接手不再從 { $tracker } 處理任何議題。
issue-links-open-automations = 開啟自動化
issue-links-stopped = { $count ->
       *[other] { $names } 已停止，因為議題連結已變更。
    }
issue-links-share-tip = 讓此儲存庫的所有複本都使用這些連結。它們是在儲存庫有 git 遠端之前選擇的。
issue-links-file-at = 此頁面讀取的是 `{ $path }` 中的副本，而不是工作區中的。
