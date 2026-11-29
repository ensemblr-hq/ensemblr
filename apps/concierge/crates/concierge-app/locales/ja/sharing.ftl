## Sharing a Task: Collaborators, Conflict copies, Published copies and the Share picker.

# Why Invite is off for a Task in a Project.
sharing-in-a-project = 招待するには、タスクをプロジェクトの外に移動してください。

# What the Collaborators panel says to a Collaborator the starter removed. $owner is the starter's address.
sharing-removed-line = { $owner } があなたをこのタスクから削除しました。

# The owner's name in that sentence when the Task doesn't say who started it.
sharing-the-owner = オーナー

# What the Collaborators panel says to a Collaborator. $owner is the starter's address.
sharing-started-by = 開始者：{ $owner }

# The label above the user's own message in a shared Task.
sharing-sender-you = あなた

# The line above the composer while one person in another Account types. $name is their address.
sharing-typing-one = { $name } が入力中…

# The line above the composer while two people type.
sharing-typing-two = { $first } と { $second } が入力中…

# The line above the composer while more than two people type. $first is one address, $count how many others.
sharing-typing-many = { $first } ほか{ $count }人が入力中…

# The Collaborators button's tooltip and the panel's heading.
sharing-collaborators = 共同編集者

# What the panel says to the Account that started the Task. Claude Code, Codex and Pi are product names.
sharing-owner-note = 同期サーバー上のユーザーを招待できます。招待した人のメッセージは、それぞれ自分のマシンで、自分の Claude Code、Codex、Pi とそのサインインを使って実行されます。

# What the panel says where the Collaborators would be, with none yet.
sharing-no-collaborators = このタスクには、まだほかに誰もいません。

# What the question before removing a Collaborator says follows.
sharing-remove-note = このタスクは相手のマシンに届かなくなります。すでに受け取った内容は、そのまま残ります。

# The title of the question before removing a Collaborator. $email is their address.
sharing-remove-title = { $email } を削除しますか？

# The button beside an address that removes that Collaborator, and the confirm button of that question.
sharing-remove = 削除

# The button that sends an invitation.
sharing-invite = 招待

# The label beside the Task's starter in the Collaborators panel. Keep it short.
sharing-started-the-task = タスクの開始者

# What the badge says a Conflict copy is. A Conflict copy is the other version kept when two Machines changed the same file.
sharing-conflicts-message = 指示またはメモリが 2 台のマシンで変更されました。もう一方のバージョンが横に保存されています。

# What the Publish panel says about who can read a copy.
sharing-publish-note = 同期サーバーが許可した人は、公開コピーをそのアドレスで読めます。あとから送るターンは含まれません。

# Why the Publish button is off while this Machine has no Account.
sharing-publish-sign-in-first = 公開するには、設定で同期サーバーにサインインしてください。

# What the Publish button's tooltip says while it can be used.
sharing-publish-tooltip = 公開

# What the panel says where the copies would be, with none yet.
sharing-publish-no-copies = このタスクには公開コピーがありません。

# The title of the question before a copy is unpublished.
sharing-unpublish-title = このコピーの公開を停止しますか？

# What that question says follows.
sharing-unpublish-note = アドレスは使えなくなり、ファイルはサーバーから削除されます。

# The button that publishes, while the Task has no copy.
sharing-publish = 公開

# The button that publishes once the Task has a copy; it makes a new copy at a new address.
sharing-publish-again = 再公開

# When a copy was published. $when is a relative time such as "5 minutes ago".
sharing-published-line = { $when }に公開

# What the panel says when a request arrives while another still runs.
sharing-publish-still-running = 実行中のリクエストが終わるまでお待ちください。

# The Publish header button's label once the Task has copies. $count is how many.
sharing-published-count = 公開済み { $count }

# The Publish panel's heading.
sharing-published-copies = 公開コピー

# The button that opens the Account settings, shown in place of Publish while signed out.
sharing-open-account-settings = アカウント設定を開く

# The button that copies a Published copy's address.
sharing-copy-address = アドレスをコピー

# The button that opens a Published copy in the browser.
sharing-open = 開く

# The button that unpublishes a copy, and the confirm button of that question.
sharing-unpublish = 公開を停止

# The search field's placeholder in the Share picker.
sharing-picker-find-a-task = タスクを検索

# What the Share picker says while it reads the selected text.
sharing-picker-reading = 選択したテキストを読み込み中…

# After the files the preview shows, how many more there are. $count is at least 1.
sharing-picker-more-files = ほか{ $count }件

# After the links the preview shows, how many more there are. $count is at least 1.
sharing-picker-more-links = { $count ->
   *[other] ほかリンク{ $count }件
}

# The picker's row that starts a new Task.
sharing-picker-new-task = 新規タスク

# The new Task row, when the picker has chosen no Project.
sharing-picker-no-project = プロジェクトなし

# The new Task row, naming the Project the Task goes in. $project is the Project's name.
sharing-picker-in-project = { $project } 内

# The picker's title.
sharing-picker-title = Concierge に送信

# What the keys at the foot of the picker do. Tab, Enter, Esc and the arrows are key names.
sharing-picker-hint = ↑↓ 選択 · Tab 新規タスクのプロジェクトを変更 · Enter コンポーザーに入れる · Esc キャンセル

# The line under the keys at the foot of the picker.
sharing-picker-nothing-sent = 「送信」を押すまで、何も送られません。

# The preview's first line when the Share holds nothing.
sharing-headline-nothing = なし

# The preview's first line when the Share holds only files. $files is how many.
sharing-headline-files = { $files ->
   *[other] ファイル{ $files }件
    }

# The preview's first line when the Share holds only links. $links is how many.
sharing-headline-links = { $links ->
   *[other] リンク{ $links }件
    }

# The preview's first line when the Share holds only text.
sharing-headline-text = テキスト

# The preview's first line when the Share holds files and links, such as "A file and a link".
sharing-headline-files-links = { $files ->
   *[other] ファイル{ $files }件
    }とリンク{ $links }件

# The preview's first line when the Share holds files and text, such as "2 files and text".
sharing-headline-files-text = { $files ->
   *[other] ファイル{ $files }件
    }とテキスト

# The preview's first line when the Share holds links and text, such as "A link and text".
sharing-headline-links-text = { $links ->
   *[other] リンク{ $links }件
    }とテキスト

# The preview's first line when the Share holds files, links and text, such as "2 files, 3 links and text".
sharing-headline-all = { $files ->
   *[other] ファイル{ $files }件
    }、リンク{ $links }件、テキスト

# What the preview says when files were left out. $count is how many, $max the most a message takes.
sharing-left-out-files = { $count ->
   *[other] ファイル{ $count }件を除外しました。このマシンでは、1 通のメッセージに最大{ $max }件まで添付できます。
}

# What the preview says when links were left out. $count is how many.
sharing-left-out-links = { $count ->
   *[other] リンク{ $count }件を除外しました。
}

# What the preview says when the shared text was cut. $kb is the size kept, in kilobytes.
sharing-left-out-text = テキストは先頭の { $kb } KB に切り詰められました。
