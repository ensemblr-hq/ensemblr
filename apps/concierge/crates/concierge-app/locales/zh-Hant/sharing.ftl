## Sharing a Task: Collaborators, Conflict copies, Published copies and the Share picker.

# Why Invite is off for a Task in a Project.
sharing-in-a-project = 先將任務移出專案，即可邀請其他人。

# What the Collaborators panel says to a Collaborator the starter removed. $owner is the starter's address.
sharing-removed-line = { $owner } 已將你從此任務移除。

# The owner's name in that sentence when the Task doesn't say who started it.
sharing-the-owner = 擁有者

# What the Collaborators panel says to a Collaborator. $owner is the starter's address.
sharing-started-by = 由 { $owner } 開始

# The label above the user's own message in a shared Task.
sharing-sender-you = 你

# The line above the composer while one person in another Account types. $name is their address.
sharing-typing-one = { $name } 正在輸入…

# The line above the composer while two people type.
sharing-typing-two = { $first } 和 { $second } 正在輸入…

# The line above the composer while more than two people type. $first is one address, $count how many others.
sharing-typing-many = { $first } 和其他 { $count } 人正在輸入…

# The Collaborators button's tooltip and the panel's heading.
sharing-collaborators = 協作者

# What the panel says to the Account that started the Task. Claude Code, Codex and Pi are product names.
sharing-owner-note = 邀請同一部同步伺服器上的成員。每位成員的訊息會在自己的裝置上執行，使用各自安裝並登入的 Claude Code、Codex 或 Pi。

# What the panel says where the Collaborators would be, with none yet.
sharing-no-collaborators = 此任務尚無其他協作者。

# What the question before removing a Collaborator says follows.
sharing-remove-note = 任務將停止同步到對方的裝置，對方已收到的內容會保留。

# The title of the question before removing a Collaborator. $email is their address.
sharing-remove-title = 要移除 { $email } 嗎？

# The button beside an address that removes that Collaborator, and the confirm button of that question.
sharing-remove = 移除

# The button that sends an invitation.
sharing-invite = 邀請

# The label beside the Task's starter in the Collaborators panel. Keep it short.
sharing-started-the-task = 已開始任務

# What the badge says a Conflict copy is. A Conflict copy is the other version kept when two Machines changed the same file.
sharing-conflicts-message = 指示或記憶在兩部裝置上都有變更。另一個版本會保留在旁邊。

# What the Publish panel says about who can read a copy.
sharing-publish-note = 同步伺服器允許存取的人都可透過網址閱讀已發佈的副本。之後傳送的對話內容不會出現在副本中。

# Why the Publish button is off while this Machine has no Account.
sharing-publish-sign-in-first = 請先在設定中登入同步伺服器，才能發佈。

# What the Publish button's tooltip says while it can be used.
sharing-publish-tooltip = 發佈

# What the panel says where the copies would be, with none yet.
sharing-publish-no-copies = 此任務尚無已發佈的副本。

# The title of the question before a copy is unpublished.
sharing-unpublish-title = 要取消發佈此副本嗎？

# What that question says follows.
sharing-unpublish-note = 此副本的網址會失效，檔案會從伺服器刪除。

# The button that publishes, while the Task has no copy.
sharing-publish = 發佈

# The button that publishes once the Task has a copy; it makes a new copy at a new address.
sharing-publish-again = 再次發佈

# When a copy was published. $when is a relative time such as "5 minutes ago".
sharing-published-line = 發佈時間：{ $when }

# What the panel says when a request arrives while another still runs.
sharing-publish-still-running = 請等待目前的請求完成。

# The Publish header button's label once the Task has copies. $count is how many.
sharing-published-count = 已發佈 { $count } 份

# The Publish panel's heading.
sharing-published-copies = 已發佈的副本

# The button that opens the Account settings, shown in place of Publish while signed out.
sharing-open-account-settings = 開啟帳號設定

# The button that copies a Published copy's address.
sharing-copy-address = 複製網址

# The button that opens a Published copy in the browser.
sharing-open = 開啟

# The button that unpublishes a copy, and the confirm button of that question.
sharing-unpublish = 取消發佈

# The search field's placeholder in the Share picker.
sharing-picker-find-a-task = 尋找任務

# What the Share picker says while it reads the selected text.
sharing-picker-reading = 正在讀取選取的文字…

# After the files the preview shows, how many more there are. $count is at least 1.
sharing-picker-more-files = 另有 { $count } 個檔案

# After the links the preview shows, how many more there are. $count is at least 1.
sharing-picker-more-links = 另有 { $count } 個連結

# The picker's row that starts a new Task.
sharing-picker-new-task = 新增任務

# The new Task row, when the picker has chosen no Project.
sharing-picker-no-project = 無專案

# The new Task row, naming the Project the Task goes in. $project is the Project's name.
sharing-picker-in-project = 位於 { $project }

# The picker's title.
sharing-picker-title = 傳送至 Concierge

# What the keys at the foot of the picker do. Tab, Enter, Esc and the arrows are key names.
sharing-picker-hint = ↑↓ 選取 · Tab 變更新任務的專案 · Enter 加入訊息輸入區 · Esc 取消

# The line under the keys at the foot of the picker.
sharing-picker-nothing-sent = 按下「傳送」後才會送出。

# The preview's first line when the Share holds nothing.
sharing-headline-nothing = 無內容

# The preview's first line when the Share holds only files. $files is how many.
sharing-headline-files = { $files } 個檔案

# The preview's first line when the Share holds only links. $links is how many.
sharing-headline-links = { $links } 個連結

# The preview's first line when the Share holds only text.
sharing-headline-text = 文字

# The preview's first line when the Share holds files and links, such as "A file and a link".
sharing-headline-files-links = { $files } 個檔案和 { $links } 個連結

# The preview's first line when the Share holds files and text, such as "2 files and text".
sharing-headline-files-text = { $files } 個檔案和文字

# The preview's first line when the Share holds links and text, such as "A link and text".
sharing-headline-links-text = { $links } 個連結和文字

# The preview's first line when the Share holds files, links and text, such as "2 files, 3 links and text".
sharing-headline-all = { $files } 個檔案、{ $links } 個連結和文字

# What the preview says when files were left out. $count is how many, $max the most a message takes.
sharing-left-out-files = 已略過 { $count } 個檔案。此裝置每則訊息最多可附加 { $max } 個檔案。

# What the preview says when links were left out. $count is how many.
sharing-left-out-links = 已略過 { $count } 個連結。

# What the preview says when the shared text was cut. $kb is the size kept, in kilobytes.
sharing-left-out-text = 只保留文字的前 { $kb } KB。
