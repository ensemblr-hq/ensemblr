
## Settings: the model and state layers (defaults, storage, network, about, shortcuts, skills, open at login, keys)

# Defaults for new Tasks, line at the top of the pane. `concierge chat` is a command; keep it in backticks.
settings-m-defaults-applies-to = メインウィンドウ、クイックパネル、`concierge chat` から作る新規タスクに適用されます。オートメーションは独自の設定を保ちます。

# Defaults for new Tasks, note under the "Follow my last choice" switch.
settings-m-defaults-follow-note = タスクのアクセスレベルや承認モードを切り替えると、新規タスクもその設定で始まります。

# Note after a change switched Grants off. { $name } is a Grant such as Browser control, { $level } the Access level.
settings-m-defaults-off-one = { $name } をオフにしました。{ $level } では許可されていません。

# Same for several Grants. { $names } is a list of Grants.
settings-m-defaults-off-many = { $names } をオフにしました。{ $level } では許可されていません。

# Confirm dialog title before every new Task starts at Full access.
settings-m-defaults-full-title = すべての新規タスクをフルアクセスで開始しますか？

# Confirm dialog text for Full access.
settings-m-defaults-full-detail = 新規タスクは、隔離なしで、あなたとして動作します。

# Confirm button for Full access.
settings-m-defaults-full-confirm = フルアクセスを使用

# Confirm dialog title before every new Task starts in Never ask mode.
settings-m-defaults-never-ask-title = すべての新規タスクを「確認なし」で開始しますか？

# Confirm dialog title before every new Task starts in Auto mode.
settings-m-defaults-auto-title = すべての新規タスクを「自動」で開始しますか？

# Confirm dialog text for Auto mode.
settings-m-defaults-auto-detail = 新規タスクは、アクセスレベルの範囲内であれば、確認せずに実行します。

# Confirm button for Auto mode.
settings-m-defaults-auto-confirm = 「自動」を使用

# Confirm dialog title before a Grant is on for every new Task. { $grant } is the Grant's name.
settings-m-defaults-grant-title = すべての新規タスクで { $grant } を使用しますか？

# Confirm dialog text for the browser control Grant.
settings-m-defaults-grant-detail-browser = 新規タスクが、ログイン済みの実際のブラウザを使用できるようになります。

# Confirm dialog text for the computer use Grant.
settings-m-defaults-grant-detail-computer = 新規タスクが、画面を見て、マウスとキーボードを操作できるようになります。ターンごとに許可が必要です。

# Confirm button for a Grant. { $grant } is the Grant's name.
settings-m-defaults-grant-confirm = { $grant } をオンにする

# Access level row note. { $note } is what the level allows, { $names } the Grants it switches off.
settings-m-defaults-level-switches-off = { $note } { $names } をオフにします。

# Approval mode row note for Ask.
settings-m-defaults-mode-ask = 書き込み、シェルコマンド、外部への操作の前に、毎回確認します。

# Approval mode row note for Auto.
settings-m-defaults-mode-auto = そのまま実行しますが、タスク自身の作業用領域の外で完全に削除する前には確認します。

# Approval mode row note for Never ask. Ask first is a Connector setting.
settings-m-defaults-mode-never-ask = 確認のために止まりません。ただし、「先に確認」に設定したコネクタは除きます。

# Model and thinking level lists, first row: Claude Code's own default.
settings-m-defaults-claude-code-default = Claude Code のデフォルト

# Model list, shown while Claude Code has not said which models it offers.
settings-m-defaults-models-unknown = Claude の起動後にモデルが表示されます。

# Model list, line under the first row when Claude Code gives no description.
settings-m-defaults-whichever-model = Claude Code が選ぶモデルを使います。

# Model list, line under the first row when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-in-use-until = Claude Code が { $name } を再び提供するまで使用します。

# Model list, warning when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-no-longer-offered = Claude Code は { $name } を提供しなくなりました。新規タスクは Claude Code のデフォルトで始まります。

# Model name with the 1M token context suffix. { $name } is the model alias, such as Sonnet.
settings-m-defaults-wide-context = { $name }（1M コンテキスト）

# Thinking level row, line under Claude Code default.
settings-m-defaults-think-default-detail = 考える長さは Claude Code が決めます。

# Thinking level row name.
settings-m-defaults-think-low = 低

# Thinking level row, line under Low.
settings-m-defaults-think-low-detail = 最速

# Thinking level row name.
settings-m-defaults-think-medium = 中

# Thinking level row, line under Medium.
settings-m-defaults-think-medium-detail = バランス

# Thinking level row name.
settings-m-defaults-think-high = 高

# Thinking level row, line under High.
settings-m-defaults-think-high-detail = より深く

# Thinking level row name.
settings-m-defaults-think-xhigh = 超高

# Thinking level row, line under Extra high.
settings-m-defaults-think-xhigh-detail = さらに深く

# Thinking level row name.
settings-m-defaults-think-max = 最大

# Thinking level row, line under Max.
settings-m-defaults-think-max-detail = 最も深く

# Storage settings, line at the top of the pane.
settings-m-storage-intro = あなたのタスクと、Concierge とそのタスクがこのコンピューターに保存しているすべてです（削除済みのタスクを含みます）。ここで削除したファイルはゴミ箱に移動します。

# Storage settings, line under the "Clean up deleted Tasks" button: what it takes and what it leaves.
settings-m-storage-cleanup-line = 対象は、作業用領域と、エージェントのセッションファイルです。フォルダやホームディレクトリに作られたファイルは残ります。それらは「タスク」で 1 件ずつ削除してください。

# Storage settings, line above the list of Tasks.
settings-m-storage-tasks-line = 現在のタスクと、ディスク上にファイルが残っている削除済みのタスクを、保持しているものとともに表示します。複数を選ぶと、まとめて削除できます。

# Storage settings, line above the orphans: files that belong to no Task.
settings-m-storage-orphans-line = Concierge が把握しているどのタスクにも属さない、作業用領域のフォルダと Claude Code のファイルです。

# Storage settings, note under the speech model row: what removing it costs.
settings-m-storage-speech-model-note = 次に音声入力を使うとき、必要なモデルがもう一度ダウンロードされます。

# Storage settings, tooltip on a disabled Move to trash button for a live Task's Scratch or Claude Code files.
settings-m-storage-in-use = タスクがまだ使用中です。削除するには、タスクを削除してください。

# Storage settings, tooltip on a disabled Move to trash button for an Output outside the cleanable folders.
settings-m-storage-outside = Concierge が整理できるフォルダの外にあります。

# Storage settings, title for a Task that has no title yet.
settings-m-storage-untitled = 無題

# Storage settings, filter choice: all Tasks, live and deleted.
settings-m-storage-shown-all = すべて

# Storage settings, filter choice: only Tasks that were not deleted.
settings-m-storage-shown-live = 使用中

# Storage settings, filter choice: only deleted Tasks.
settings-m-storage-shown-deleted = 削除済み

# Storage settings, sort choice: largest first.
settings-m-storage-sort-size = サイズ

# Storage settings, sort choice: latest first.
settings-m-storage-sort-date = 日付

# Storage settings, Project filter choice for a Project without a name.
settings-m-storage-unnamed-project = 名前のないプロジェクト

# Storage settings, Project filter choice for Tasks in no Project.
settings-m-storage-no-project = プロジェクトなし

# Storage settings, Project filter button when no Project is picked.
settings-m-storage-all-projects = すべてのプロジェクト

# Dialog title before a deleted Task is removed from the Sync server. { $title } is the Task's title.
settings-m-storage-remove-title = 「{ $title }」をサーバーから削除しますか？

# Dialog text under that title. { $server } is the Sync server's host.
settings-m-storage-remove-note = 履歴、ファイル、公開コピーは、{ $server } から完全に削除されます。このタスクを持つすべてのマシン（あなたのマシンと、共有先のマシン）は、次に同期したときに、それぞれのコピーを削除します。まだ同期していないマシンには、同期するまでコピーが残ります。この操作は取り消せません。

# Task title used inside the remove-from-server question when the Task has no title.
settings-m-storage-untitled-task = 無題のタスク

# Line under a Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-active = 最終稼働：{ $when }

# Line under a deleted Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-deleted = 削除：{ $when }

# Storage totals bar legend: Task Scratch folders.
settings-m-storage-share-scratch = 作業用領域

# Storage totals bar legend: files attached to messages.
settings-m-storage-share-attachments = 添付ファイル

# Storage totals bar legend: Outputs kept outside a Scratch folder.
settings-m-storage-share-outputs-elsewhere = 作業用領域外の出力

# Storage totals bar legend: Claude Code session files.
settings-m-storage-share-claude-sessions = Claude Code のセッション

# Storage totals bar legend: Codex session files.
settings-m-storage-share-codex-sessions = Codex のセッション

# Storage totals bar legend: Pi session files.
settings-m-storage-share-pi-sessions = Pi のセッション

# Storage totals bar legend: Muse Code session files.
settings-m-storage-share-muse-sessions = Muse Code のセッション

# Storage totals bar legend: downloaded speech models.
settings-m-storage-share-speech-models = 音声モデル

# Storage totals bar legend: Concierge's database.
settings-m-storage-share-database = データベース

# Storage item kind label: a Scratch folder.
settings-m-storage-kind-scratch = 作業用領域

# Storage item kind label: an Output the Task created.
settings-m-storage-kind-created = 作成

# Storage item kind label: an Output the Task changed.
settings-m-storage-kind-changed = 変更

# Storage item kind label: a folder the Task works in.
settings-m-storage-kind-work-folder = 作業フォルダ

# Storage item kind label: the downloaded speech model.
settings-m-storage-kind-speech-model = 音声モデル

# Storage item line when the file is gone.
settings-m-storage-missing = 見つかりません

# Storage item line. { $size } is a size such as 2.1 MB.
settings-m-storage-in-attachments = 添付ファイル：{ $size }

# Storage item line for an Output or work folder inside the Task's Scratch.
settings-m-storage-in-scratch = 作業用領域内

# Summary of files a bulk action moves to the trash, such as "3 items, 2.1 MB".
settings-m-storage-batch-summary = { $count ->
   *[other] { $count }項目、{ $size }
}

# Count of files, such as "3 items".
settings-m-storage-items = { $count ->
   *[other] { $count }項目
}

# Message after files were moved to the trash. { $size } is the space freed.
settings-m-storage-trashed = { $count ->
   *[other] { $count }項目（{ $size }）をゴミ箱に移動しました。
}

# Storage settings, tooltip on a deleted Task that can't be picked for bulk cleanup.
settings-m-storage-nothing-to-clean = フォルダまたはホームディレクトリ内のファイルだけが残っています。1 件ずつ削除してください。

settings-m-storage-hidden-tasks = ディスクに何も残っていない削除済みタスク{ $count }件は非表示です。

# Storage settings, bulk summary under the list. "Tasks" are Concierge Tasks.
settings-m-storage-bulk-summary = { $count ->
   *[other] タスク{ $count }件、{ $size }
}

# Dialog title before deleting one picked Task. { $title } is the Task's title.
settings-m-storage-bulk-delete-one = 「{ $title }」を削除しますか？

# Dialog title before deleting several picked Tasks.
settings-m-storage-bulk-delete-many = { $count ->
   *[other] タスク{ $count }件を削除しますか？
}

# Dialog text when the one picked Task was deleted already. { $size } is the space its files take.
settings-m-storage-bulk-description-already-one = すでに削除済みです。作業用領域とセッションファイル（{ $size }）はゴミ箱に移動します。フォルダやホームディレクトリに作られたファイルは残ります。

# Dialog text when every picked Task was deleted already.
settings-m-storage-bulk-description-already-many = すでに削除済みです。作業用領域とセッションファイル（{ $size }）はゴミ箱に移動します。フォルダやホームディレクトリに作られたファイルは残ります。

# Dialog text when the one picked Task is live.
settings-m-storage-bulk-description-live-one = 会話は削除され、作業用領域とセッションファイル（{ $size }）はゴミ箱に移動します。フォルダやホームディレクトリに作られたファイルは残ります。

# Dialog text when several live Tasks are picked.
settings-m-storage-bulk-description-live-many = 会話は削除され、作業用領域とセッションファイル（{ $size }）はゴミ箱に移動します。フォルダやホームディレクトリに作られたファイルは残ります。

# Dialog text when live Tasks are picked together with exactly one that was deleted already.
settings-m-storage-bulk-description-mixed-one = 会話は削除され、作業用領域とセッションファイル（{ $size }）はゴミ箱に移動します。そのうち 1 件はすでに削除済みで、ファイルだけが残っています。フォルダやホームディレクトリに作られたファイルは残ります。

# Dialog text when live Tasks are picked together with { $already } that were deleted already (two or more).
settings-m-storage-bulk-description-mixed-many = 会話は削除され、作業用領域とセッションファイル（{ $size }）はゴミ箱に移動します。そのうち{ $already }件はすでに削除済みで、ファイルだけが残っています。フォルダやホームディレクトリに作られたファイルは残ります。

# Storage settings, row over the list while nothing is picked.
settings-m-storage-select-all = すべて選択

# Storage settings, row over the list. { $picked } of { $selectable } Tasks are picked and take { $size }.
settings-m-storage-selection-line = { $selectable }件中{ $picked }件を選択 · { $size }

# Message after Tasks were deleted from the Storage list.
settings-m-storage-bulk-deleted = { $count ->
   *[other] タスク{ $count }件を削除しました。
}

# Error when the one live Task could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-one = タスクを削除できませんでした。（{ $error }）

# Error when some of several live Tasks could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-many = { $asked }件中{ $failed }件のタスクを削除できませんでした。（{ $error }）

# Delete Task dialog text when the Task's storage was not read yet.
settings-m-storage-deletion-general = 会話は削除され、作業用領域とセッションファイルはゴミ箱に移動します。フォルダ内で変更したファイルは残ります。

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-scratch = 作業用領域（{ $size }）

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-claude = Claude Code のセッション（{ $size }）

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-codex = Codex のセッション（{ $size }）

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-pi = Pi のセッション（{ $size }）

# Part of the delete question: the Muse Code session. { $size } is its size, such as 48 KB.
settings-m-storage-deletion-muse = Muse Code のセッション（{ $size }）

# Delete Task dialog text when no files go to the trash.
settings-m-storage-deletion-nothing = 会話が削除されます。

# Delete Task dialog text when one thing goes to the trash. { $what } is such as "its Scratch (2.1 MB)".
settings-m-storage-deletion-one = 会話は削除され、{ $what }はゴミ箱に移動します。

# Delete Task dialog text when two things go to the trash.
settings-m-storage-deletion-two = 会話は削除され、{ $first }と{ $second }はゴミ箱に移動します。

# Delete Task dialog, added after the text above when the Task created Outputs outside its Scratch.
settings-m-storage-deletion-with-outputs = { $moved } 作業用領域の外にも、下のファイルを作成しています。チェックしない限り、そのまま残ります。

# Network settings, line at the top of the pane: what the lists are for and when a change takes hold.
settings-m-network-applies-to = ホームアクセス未満のすべてのタスクと実行に、エージェントが次に起動したときから適用されます。すでに実行中のものは、起動時のホストを使い続けます。

# Network settings note on what no list can do. `:28981` is a port.
settings-m-network-ports-note = ホームアクセス未満では、タスクがアクセスできるのはポート 80 と 443 だけです。`:28981` の Paperless など、ほかのポートにはホームアクセスを使用してください。

# Network settings note on why a host on this computer can stay blocked after it was added.
settings-m-network-localhost-note = このコンピューターだけを指す名前は、`localhost` かそのアドレスも一覧に追加しない限り、ブロックされたままです。

# Network settings line above the user's own hosts. Folder access and Sandboxed are access levels.
settings-m-network-your-hosts-line = フォルダアクセスでは、これらにアクセスできます。サンドボックスではアクセスできず、ハーネスに必要なホストだけを使います。

# Network settings line above a Connector's hosts. Home access, Sandboxed are access levels.
settings-m-network-servers-line = 各コネクタは、ホームアクセス未満のすべてのレベル（サンドボックスを含む）で、そのホストにアクセスできます。

# Network settings line above the built-in hosts.
settings-m-network-built-in-line = すべてのタスクに、すでに含まれています。

# Network settings line above the hosts a Task's proxy refused.
settings-m-network-refused-line = ホストを追加すると、フォルダアクセスでアクセスできるようになります。以下は、タスクがアクセスを試みて拒否されたホストです。

# Alert note when the network settings file is invalid; what is wrong with the file shows under it.
settings-m-network-problem-note = ネットワーク設定ファイルを修正するまで、フルアクセス未満のタスクは開始できません。ファイルを開き、下の問題を修正してから、もう一度お試しください。

# Placeholder of the host field while it is empty.
# Same as English.
settings-m-network-placeholder = example.com

# Refusal under the host field when the host is already listed. { $host } is the typed host.
settings-m-network-already-in-list = `{ $host }` はすでにこの一覧にあります。

# Refusal under the host field when a listed pattern covers the typed host.
settings-m-network-list-covers = この一覧の `{ $listed }` が、すでに `{ $host }` を含んでいます。

settings-m-network-invalid = `{ $host }` はホスト名、`*.` ワイルドカード、IPアドレスのいずれでもありません。
settings-m-network-apex = これは{ $apex }のサブドメインが対象で、{ $apex }自体は含みません。必要な場合は{ $apex }も追加してください。
settings-m-network-shared-service = { $service }は誰のサイトでもホストするため、*.{ $service }ではタスクが他人のものを含むすべてのサイトにアクセスできます。正確なホストを指定してください。
settings-m-network-top-level = *.{ $domain }は.{ $domain }のすべてのサイトが対象です。必要なホストを指定してください。

# Refusal under the host field when a built-in host is reached at every access level.
settings-m-network-reached-every-level = どのレベルでも、すでに `{ $host }` にアクセスできます。

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-every-level-through = どのレベルでも、`{ $through }` を通じて、すでに `{ $host }` にアクセスできます。

# Refusal under the host field when a built-in host is reached by Folder access.
settings-m-network-reached-folder-access = フォルダアクセスでは、すでに `{ $host }` にアクセスできます。

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-folder-access-through = フォルダアクセスでは、`{ $through }` を通じて、すでに `{ $host }` にアクセスできます。

# About, and the copied version info: the build of a development build.
settings-m-about-development-build = 開発ビルド

# About, "Installed" row: the app was built from source, not installed as an AppImage or from Nix.
settings-m-about-install-mac-app = Mac アプリ
settings-m-about-install-source = ソースからビルド

# Copied version info line. { $build } is a commit and date, or the development build text.
settings-m-about-build-line = ビルド：{ $build }

# Copied version info line. { $install } is AppImage, Nix or the built-from-source text.
settings-m-about-installed-line = インストール方法：{ $install }

# Copied version info line. { $id } is the app id, such as dev.ensemblr.concierge.
settings-m-about-app-id-line = アプリ ID：{ $id }

# Copied version info line. { $version } is the daemon's version.
settings-m-about-service-line = バックグラウンドサービス：{ $version }

# Row label in the report's App section.
settings-m-about-row-version = バージョン

# Row label in the report's App section.
settings-m-about-row-build = ビルド

# Row label in the report's App section.
settings-m-about-row-installed = インストール方法

# Row label in the report's App section.
settings-m-about-row-app-id = アプリ ID

# Shortcuts settings, command name: start a new chat.
settings-m-shortcuts-label-new-chat = 新規チャット

# Shortcuts settings, command name: open Settings.
settings-m-shortcuts-label-open-settings = 設定を開く

# Shortcuts settings, command name: search across all Tasks.
settings-m-shortcuts-label-search-tasks = すべてのタスクを検索

# Shortcuts settings, command name: go to the previous Task in the sidebar.
settings-m-shortcuts-label-previous-task = 前のタスク

# Shortcuts settings, command name: go to the next Task in the sidebar.
settings-m-shortcuts-label-next-task = 次のタスク

# Shortcuts settings, command name: scroll to the message the user wrote before.
settings-m-shortcuts-label-previous-prompt = 前のプロンプト

# Shortcuts settings, command name: scroll to the message the user wrote after.
settings-m-shortcuts-label-next-prompt = 次のプロンプト

# Shortcuts settings, command name: toggle the sidebar.
settings-m-shortcuts-label-toggle-sidebar = サイドバーを表示/非表示

# Shortcuts settings, command name: toggle the Outputs panel.
settings-m-shortcuts-label-toggle-outputs = 出力を表示/非表示

# Shortcuts settings, command name on macOS: the app stays in the menu bar, so this closes windows only.
settings-m-shortcuts-label-close-all-windows = すべてのウインドウを閉じる

# Shortcuts settings, command name on Linux: quit the app.
settings-m-shortcuts-label-quit = 終了

# Shortcuts settings, line under the search command.
settings-m-shortcuts-description-search-tasks = カーソルをサイドバーの検索ボックスに移します。

# Shortcuts settings, line under the previous and next prompt commands.
settings-m-shortcuts-description-prompt-jump = 開いているタスクを、前後に書いたメッセージまでスクロールします。

# Shortcuts settings, line under the close-all-windows command on macOS.
settings-m-shortcuts-description-quit-mac = Concierge はメニューバーで実行され続けます。終了するには、メニューバーのアイコンから行います。

# Shortcuts settings, line under the quit command on Linux.
settings-m-shortcuts-description-quit = どの Concierge ウィンドウからでも使えます。

# Shortcuts settings, warning under a command whose keystroke another command has. { $command } is that command's name.
settings-m-shortcuts-clash-command = 「{ $command }」のショートカットでもあります

# Shortcuts settings, warning under a command whose keystroke text fields act on.
settings-m-shortcuts-clash-text-fields = テキストフィールドがこのキーを使います

# Send key setting, detail under the Enter option on Linux.
settings-m-shortcuts-detail-enter-linux = Shift+Enter で改行します。

# Send key setting, detail under the Enter option on macOS. ⇧ is the Shift key glyph.
settings-m-shortcuts-detail-enter-mac = ⇧Enter で改行します。

# Send key setting, detail under the Ctrl+Enter (⌘Enter on macOS) option.
settings-m-shortcuts-detail-ctrl-enter = Enter で改行します。

# Composer hint. { $keys } is the key that sends, such as Enter or Ctrl+Enter.
settings-m-shortcuts-hint-send = { $keys } で送信

# Quick panel hint under an answer. { $keys } is the key that sends.
settings-m-shortcuts-hint-quick-panel = { $keys } で質問 · Esc で閉じる

# Skills section, text under the section title. Scratch is a Task's own folder.
settings-m-skills-intro = スキルは、作業内容に合うときに、どのエージェントでも読み込む指示です。ほかのマシンにも同期されます。フルアクセス未満では、タスクは新しいスキルを作業用領域に残すので、そこから追加してください。

# Skills section, line under the Concierge Skills title.
settings-m-skills-concierge-line = 新規タスクには、各エージェント自身のスキルに加えて、オンのスキルが渡されます。

# Skills section, shown when the list of Concierge Skills is empty.
settings-m-skills-none-yet = Concierge のスキルはまだありません。追加すると、すべてのエージェントが使えます。

# Skills section, line under the agents' own skills title.
settings-m-skills-harnesses-line = エージェント自身が管理しているため、Concierge は一覧表示のみ行います。追加や削除は、エージェント側で行ってください。

# Skills section, shown when an agent's list holds none.
settings-m-skills-no-own = 独自のスキルはまだありません。

# Delete dialog title. { $name } is the Skill's name.
settings-m-skills-delete-title = 「{ $name }」を削除しますか？

# Delete dialog text under the title.
settings-m-skills-delete-note = アカウントのすべてのマシンで、新規タスクがこのスキルを受け取らなくなります。この操作は取り消せません。

# Count of an agent's own skills, next to its name.
settings-m-skills-counted = { $count ->
    [0] スキルなし
   *[other] スキル{ $count }件
}

# Where an agent keeps its skills, one folder. { $directory } is a path in backticks, drawn as code.
settings-m-skills-looks-in-one = { $directory } を参照します。

# Where an agent keeps its skills, several folders. { $first } is a comma-separated list of paths in backticks, { $last } the final one.
settings-m-skills-looks-in-many = { $first }、{ $last } を参照します。

# Skill editor title for a new Skill.
settings-m-skills-new-title = 新規スキル

# Skill editor title for an existing Skill. { $name } is the Skill's name.
settings-m-skills-edit-title = { $name } を編集

# Where on macOS the user turns Concierge back on after turning it off. Match the wording of the system's own Settings app.
settings-m-open-at-login-login-items = システム設定 › 一般 › ログイン項目と拡張機能

# Open at login row where a Nix configuration decides.
settings-m-open-at-login-managed-by-nix = Nix の設定で管理されています。

# Open at login row when the user turned the Mac app off in System Settings. { $where } is the System Settings path.
settings-m-open-at-login-system-settings = Concierge は { $where } でオフになっています。そこでオンに戻してください。

# Open at login row on Linux where home-manager decides. { $option } is a home-manager option name.
settings-m-open-at-login-nix-linux = `{ $option }` で変更します。

# Open at login row on macOS where a Nix configuration decides.
settings-m-open-at-login-nix-mac = Nix の設定で Concierge を起動している場所で変更してください。

# Open at login row when the AppImage leaves the autostart entry to another installation.
settings-m-open-at-login-other-installation = Concierge は、home-manager など別の方法でもここにインストールされており、AppImage はそのインストールには触れません。そのインストールを設定している場所で変更してください。

# Open at login row on Linux for a build that is neither the AppImage nor started by Nix.
settings-m-open-at-login-nothing-linux = ログイン時に開くのは、AppImage または Nix の Concierge だけです。このビルドはどちらでもありません。

# Open at login row on macOS for a binary run outside its app bundle.
settings-m-open-at-login-nothing-mac = ログイン時に開くのは、アプリケーションフォルダの Concierge.app だけです。このビルドは、アプリバンドルの外で実行されています。

# Recovery key field, while it is empty. Shows the shape of the key; keep the groups of four.
# Same as English.
settings-m-keys-placeholder = XXXX-XXXX-XXXX-…

# Recovery key row while signing in to an Account that exists already.
settings-m-keys-sign-in-key-line = アカウント内のすべてが、このキーで暗号化されています。キーがないと、このマシンはサインインできても、何も同期されません。

# Row that unlocks an Account. The key is 32 letters and digits.
settings-m-keys-unlock-line = 控えたとおりの、32 文字の英数字です。

# Fingerprint row in Settings. Collaborators are the people a Task is shared with.
settings-m-keys-fingerprint-line = 共同編集者に表示される、あなたのフィンガープリントです。相手のものと異なる場合は、一致するまで何も共有しないでください。

# Recovery key row of an Account that can make a new key.
settings-m-keys-recovery-row-line = 新しいマシンでこのアカウントを開くために使います。

# Dialog title before a new Recovery key replaces the old one.
settings-m-keys-new-key-title = 新しい復旧キーを作成しますか？

# Dialog note under the new-key question.
settings-m-keys-new-key-note = 現在の復旧キーは使えなくなります。以降、新しいマシンは新しいキーでのみアカウントを読み取れます。すでにサインイン済みのマシンは、引き続き同期されます。

# Title of the screen that shows a Recovery key made with the Account.
settings-m-keys-save-title = 復旧キーを保存してください

# Title of the screen that shows a Recovery key that replaced another.
settings-m-keys-save-new-title = 新しい復旧キーを保存してください

# Line on the Recovery key screen saying what the key is for.
settings-m-keys-save-line = 新しいマシンがアカウントの内容を読み取るには、このキーが必要です。パスワードマネージャーに保管するか、書き留めてください。表示されるのは、この 1 回だけです。

# Line on the Recovery key screen saying the old key no longer works.
settings-m-keys-old-key-gone = 古い復旧キーは使えなくなりました。

# Warning on the Recovery key screen about losing the key.
settings-m-keys-loss-warning = このキーと、アカウントにサインインしているすべてのマシンを失うと、データは完全に失われます。サーバーの管理者を含め、誰も復元できません。

# Checkbox label that has to be ticked before the Recovery key screen closes.
settings-m-keys-kept-label = 安全な場所に保管しました

# Line above the fingerprints in a shared Task's Collaborator list.
settings-m-keys-compare-line = Concierge の外で、それぞれのフィンガープリントを本人と照合してください。一致しない場合、キーがすり替えられた可能性があります。一致するまで何も共有しないでください。

# Warning under a Collaborator whose key changed after they were invited.
settings-m-keys-changed-since-invited = 招待してから、相手のキーが変わりました。これ以上共有する前に、このフィンガープリントを本人と確認してください。

# Warning under the Task's starter whose key changed after the Collaborator joined.
settings-m-keys-changed-since-joined = あなたが参加してから、相手のキーが変わりました。これ以上共有する前に、このフィンガープリントを本人と確認してください。

# Line under the Recovery key screen's title. { $email } is the Account's email, { $host } the server.
settings-m-keys-for-line = `{ $host }` の `{ $email }` 用です。

# Defaults for new Tasks, error line when a change failed. { $error } is the daemon's reason.
settings-m-defaults-change-failed = デフォルトを変更できませんでした。もう一度お試しください。（{ $error }）

# Network settings, error line when a change to the hosts failed. { $error } is the daemon's reason.
settings-m-network-change-failed = ホストを変更できませんでした。もう一度お試しください。（{ $error }）

# Skills section, error line when turning a Skill on or off failed. { $error } is the daemon's reason.
settings-m-skills-toggle-failed = スキルのオン/オフを切り替えられませんでした。もう一度お試しください。（{ $error }）

# Skills section, error line when deleting a Skill failed. { $error } is the daemon's reason.
settings-m-skills-delete-failed = スキルを削除できませんでした。もう一度お試しください。（{ $error }）

# Skills section, error line when reading a Skill failed. { $error } is the daemon's reason.
settings-m-skills-read-failed = スキルを読み取れませんでした。（{ $error }）

# Storage settings, error line when removing a Task from the Sync server failed. { $error } is the reason.
settings-m-storage-remove-failed = サーバーから削除できませんでした。もう一度お試しください。（{ $error }）

# Storage settings, error line when moving files to the trash failed. { $error } is the reason.
settings-m-storage-trash-failed = ゴミ箱に移動できませんでした。もう一度お試しください。（{ $error }）

# Storage settings, error line when moving deleted Tasks' files to the trash failed. { $error } is the reason.
settings-m-storage-bulk-trash-failed = ファイルをゴミ箱に移動できませんでした。（{ $error }）

# Open at login row, error line when changing the setting failed. { $error } is the reason.
settings-m-open-at-login-change-failed = ログイン時に Concierge を開くかどうかを変更できませんでした。もう一度お試しください。（{ $error }）

# Open at login row, error line when reading what starts at login failed. { $error } is the reason.
settings-m-open-at-login-read-failed = ログイン時に起動するものを読み取れませんでした。（{ $error }）

## Settings panes: General, Hotkeys, Network, Storage, Skills, About, Defaults, Ensemblr Bridge, Connectors, and the parts they share.

# General pane, the Open at login row's description.
settings-general-open-at-login-description = ログイン時に Concierge を起動します。

# General pane, under the Startup heading (macOS).
settings-general-startup-line-macos = ログイン時、Concierge はウィンドウを開かずにメニューバーで起動します。オートメーションは、どちらの場合もログイン時に実行されます。

# General pane, under the Startup heading (Linux).
settings-general-startup-line-other = ログイン時、Concierge はウィンドウを開かずにトレイで起動します。オートメーションは、どちらの場合もログイン時に実行されます。

# General pane, shown while the system hasn't answered yet.
settings-general-checking = ログイン時に起動するものを確認中…

# General pane, the locked value when a Nix configuration turns Open at login on; keep it short.
settings-general-on = オン

# General pane, the locked value when a Nix configuration turns Open at login off; keep it short.
settings-general-off = オフ

# General pane, the label of the Open at login row.
settings-general-open-at-login = ログイン時に開く

# General pane, button that reads the login list again after a failure.
settings-general-try-again = 再試行

# General pane, the section heading.
settings-general-startup = 起動

# Settings panes, button that loads a pane again after a failure.
settings-parts-try-again = 再試行

# Settings panes, the failure line: what failed, then why. $what is the pane's own sentence, $reason the daemon's words.
settings-parts-failed-with-reason = { $what }：{ $reason }

# About pane, under the name. { $version } is the version number.
settings-about-version = バージョン { $version }

# About pane, row label for the build.
settings-about-build = ビルド

# About pane, row label for how Concierge was installed.
settings-about-installed = インストール方法

# About pane, row label for who made Concierge.
settings-about-creator = 作者

# About pane, row label for the application id.
settings-about-app-id = アプリ ID

# About pane, row label for the background service.
settings-about-background-service = バックグラウンドサービス

# About pane, row label for the license.
settings-about-license = ライセンス

# About pane, row label for the Rust crates' licenses.
settings-about-rust-crates = Rust クレート

# About pane, heading of the open source software section.
settings-about-open-source = オープンソースソフトウェア

# About pane, button that copies the version info; keep it short.
settings-about-copy-version = バージョン情報をコピー

# About pane, shown beside the Copy button for a moment after copying.
settings-about-copied = コピーしました

# About pane, tooltip of the Quit button. { $keys } is the shortcut.
settings-about-quit-tooltip = Concierge を終了（{ $keys }）

# About pane, button that quits the app; keep it short.
settings-about-quit = Concierge を終了

# Connectors pane, heading of the section with the default for every Task.
settings-connectors-default-title = すべてのタスクのデフォルト

# Connectors pane, shown when reading the Connectors failed, before the reason.
settings-connectors-waiting-failed = コネクタを読み込めませんでした

# Connectors pane, shown while the Connectors load.
settings-connectors-waiting-loading = コネクタを読み込み中…

# Connectors pane, button that shows or hides how a Connector starts and its tools' own names.
settings-connectors-technical = 技術的な詳細

# Connectors pane, shown under an open Connector that listed no tools.
settings-connectors-no-tools = 前回の接続時、ツールは提供されませんでした。

# Connectors pane, in an opened Connector that isn't connected and has no known tools.
settings-connectors-tools-once-connected = 接続するとツールが表示されます。

# Connectors pane, button that shows or hides a Connector's tools. { $count } is how many.
settings-connectors-tools-count = ツール · { $count }

# Ensemblr Bridge pane, the line under the default section's heading.
settings-ensemblr-default-line = プロジェクトまたはタスク自身が変更しない限り、すべてのタスクに適用されます。タスクには、リンクした Ensemblr プロジェクトも必要です。プロジェクトの Ensemblr タブか、コンポーザーのブリッジボタンでリンクしてください。

# Ensemblr Bridge pane, the line under the Messages heading.
settings-ensemblr-messages-line = Ensemblr のエージェントは、ここで指定したタスクにメッセージを書き込めます。

# Ensemblr Bridge pane, heading of the section that says how Ensemblr is.
settings-ensemblr-status = ステータス

# Ensemblr Bridge pane, heading of the section with the default for every Task.
settings-ensemblr-default-title = すべてのタスクのデフォルト

# Ensemblr Bridge pane, heading of the section that picks the Task that takes Ensemblr's agents' messages.
settings-ensemblr-messages = メッセージ

# Defaults pane, shown when reading the defaults failed, before the reason.
settings-defaults-waiting-failed = デフォルトを読み込めませんでした

# Defaults pane, shown while the defaults load.
settings-defaults-waiting-loading = デフォルトを読み込み中…

# Defaults pane, the Harness row's description.
settings-defaults-harness-line = 新規タスクで使うエージェントです。タスクは、最初のメッセージまで切り替えられます。

# Defaults pane, under the model section's heading.
settings-defaults-model-line = 新規の Claude Code タスクが実行するモデルと、回答前に考える長さです。ほかのエージェントのタスクは、それぞれのデフォルトで始まります。選んだ思考レベルがないモデルでは、最も近いレベルが使われます。

# Defaults pane, heading of the Access level section.
settings-defaults-access-title = アクセスレベル

# Defaults pane, under the Access level heading.
settings-defaults-access-line = 新規タスクがアクセスできる範囲です。

# Defaults pane, heading of the Approval mode section.
settings-defaults-approval-title = 承認モード

# Defaults pane, under the Approval mode heading. Ask, Auto and Never ask are the mode names.
settings-defaults-approval-line = 新規タスクが実行前に確認するかどうかです。「確認」と「自動」では、アクセスレベルの範囲外の操作は確認し、「確認なし」では拒否します。

# Defaults pane, heading of the Grants section.
settings-defaults-grants-title = 許可

# Defaults pane, under the Grants heading.
settings-defaults-grants-line = 新規タスクが、アクセスレベルを超えてアクセスできる範囲です。

# Defaults pane, the Model row's description when the chosen model has none.
settings-defaults-model-fallback = 新規タスクが開始するモデルです。

# Defaults pane, label of the Model row.
settings-defaults-model = モデル

# Defaults pane, title of the section on the Subagents a Task's agent starts.
settings-defaults-agents-title = サブエージェント

# Defaults pane, under that title.
settings-defaults-agents-line = タスクのエージェントが作業を分担するために起動するエージェントです。変更は、このコンピューターのすべてのタスクに、次のターンから適用されます。

# Defaults pane, label of the switch that lets a Task's agent start Subagents on other agents than its own, such as Codex from Claude Code.
settings-defaults-cross-harness = ハーネス間のオーケストレーション

# Defaults pane, that switch's description.
settings-defaults-cross-harness-line = タスクのエージェントは、ここにインストールされているどのエージェントでもサブエージェントを起動できます。オフにすると、自分と同じエージェントでのみ起動します。

# Defaults pane, label of the switch for the Subagents an agent has itself. `{ $harness }` is its name, such as Codex.
settings-defaults-native-subagents = { $harness } 独自のサブエージェント

# Defaults pane, that switch's description.
settings-defaults-native-subagents-line = { $harness } は自身のツールでもサブエージェントを起動できます。オフにすると、Concierge を通してのみ起動します。

# Defaults pane, label of the row for Muse Code's Contributor mode, a setting of Muse Code's own.
settings-defaults-contributor = Contributor モード

# Defaults pane, the Contributor mode row's description.
settings-defaults-contributor-line = Muse のサブスクリプションでは、Meta がプロンプト、コード、回答をモデルの学習に使うことがあります。その代わり、利用枠が増えます。

# Defaults pane, Contributor mode: the choice that follows Muse Code's own setting.
settings-defaults-contributor-as-in-muse = Muse Code の設定に従う

# Under that choice in the menu. /settings is a command in Muse Code; keep it.
settings-defaults-contributor-as-in-muse-line = Muse 側の /settings の設定に従います。

# Defaults pane, Contributor mode: the choice that turns it off for every Muse Code Task.
settings-defaults-contributor-off = オフ

# Under that choice in the menu.
settings-defaults-contributor-off-line = タスクが送る内容を、Meta は学習に使いません。次にタスクを開始したときから適用されます。

# Defaults pane, heading of the model and thinking level section.
settings-defaults-model-title = モデルと思考レベル

# Defaults pane, label of the Harness row.
settings-defaults-harness = ハーネス

# Defaults pane, label of the Thinking level row.
settings-defaults-thinking = 思考レベル

# Defaults pane, label of the switch that makes a Task's last level or mode the default.
settings-defaults-follow = 前回の選択に従う

# Hotkeys pane, the recorder's button text while it waits for the new keys; keep it short, it sits in a button.
settings-hotkeys-recording = 新しいショートカットを押す · Esc で中止

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Linux keyboards.
settings-hotkeys-needs-modifier-linux = Ctrl、Alt、Super のいずれかを押しながらキーを押すか、F キーを使用してください。

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Mac keyboards.
settings-hotkeys-needs-modifier-mac = Control、Option、Command のいずれかを押しながらキーを押すか、F キーを使用してください。

# Hotkeys pane, what an unbound global shortcut shows; keep it short.
settings-hotkeys-not-set = 未設定

# Hotkeys pane, under a global shortcut whose keys change only in the desktop's settings.
settings-hotkeys-change-in-desktop = デスクトップのキーボード設定で変更してください。

# Hotkeys pane, macOS: under a global shortcut that couldn't be registered.
settings-hotkeys-keys-taken = 別のアプリがすでにこのキーを使っています。クイックパネルは、引き続きメニューバーのアイコンから開けます。

# Hotkeys pane, macOS: under a shortcut other than the Quick panel's that couldn't be registered.
settings-hotkeys-keys-taken-other = 別のアプリがすでにこのキーを使っています。

# Hotkeys pane, heading of the global shortcuts section.
settings-hotkeys-global-title = グローバルショートカット

# Hotkeys pane, under the global shortcuts heading.
settings-hotkeys-global-line = これらのキーはデスクトップが管理します。Concierge の実行中は、どのアプリからでも使えます。

# Hotkeys pane, macOS: under the global shortcuts heading.
settings-hotkeys-global-line-mac = これらのキーは Concierge が設定します。実行中は、どのアプリからでも使えます。

# Hotkeys pane, heading of the section that picks the key that sends a message.
settings-hotkeys-send-title = メッセージの送信キー

# Hotkeys pane, under the Send messages with heading.
settings-hotkeys-send-line = メインウィンドウとクイックパネルで使います。

# Hotkeys pane, button that resets every in-app shortcut.
settings-hotkeys-reset-all = すべてデフォルトに戻す

# Hotkeys pane, heading of the in-app shortcuts section.
settings-hotkeys-in-app-title = アプリ内ショートカット

# Hotkeys pane, under the in-app shortcuts heading.
settings-hotkeys-in-app-line = ショートカットをクリックするか、選択して Enter キーを押してから、新しいキーを押してください。

# Hotkeys pane, tooltip of a shortcut's keys button. { $command } is the command's name.
settings-hotkeys-change-for = 「{ $command }」のショートカットを変更

# Hotkeys pane, tooltip of the button that resets one shortcut. { $keys } are its default keys.
settings-hotkeys-back-to = { $keys } に戻す

# Hotkeys pane, shown while the global shortcuts are being set up.
settings-hotkeys-setting-up = 設定中…

# Hotkeys pane, button that opens the desktop's shortcut settings; keep it short.
settings-hotkeys-change = 変更…

# Hotkeys pane, warning when the desktop's shortcut settings couldn't be opened. { $failure } is the reason.
settings-hotkeys-settings-failed = デスクトップのショートカット設定を開けませんでした。（{ $failure }）

# Hotkeys pane, the value of a global shortcut that is turned off; keep it short.
settings-hotkeys-off = オフ

# Hotkeys pane, under a turned-off global shortcut. { $switch } is an environment variable name.
settings-hotkeys-turned-off = { $switch } によりオフになっています。

# Hotkeys pane, above the command to bind by hand.
settings-hotkeys-bind-by-hand = デスクトップの設定で、このコマンドをキーに割り当ててください：

# Network pane, button that adds a refused host to the allowed hosts; keep it short.
settings-network-add = 追加

# Network pane, button that hides the refused hosts; keep it short.
settings-network-dismiss = 閉じる

# Network pane, heading of the section that lists hosts a Task's proxy refused.
settings-network-refused-title = タスクで拒否されたホスト

# Network pane, shown in an empty host list the user can add to.
settings-network-none-yet = まだありません。

# Network pane, shown in an empty host list the user can't change.
settings-network-none = なし。

# Network pane, heading of the section with the hosts the user allows.
settings-network-your-hosts-title = 追加したホスト

# Network pane, heading of the section with the hosts each Connector may reach.
settings-network-connectors-title = コネクタ

# Network pane, row label for the hosts every level may reach.
settings-network-every-level = すべてのレベル

# Network pane, row label for the hosts Folder access adds.
settings-network-folder-access-adds = フォルダアクセスで追加

# Network pane, heading of the section with the hosts that are always allowed.
settings-network-built-in-title = 組み込み

# Network pane, row label for the path of the settings file.
settings-network-file = ファイル

# Network pane, row label for the path a settings file link points to.
settings-network-links-to = リンク先

# Network pane, button that opens the settings file; keep it short.
settings-network-open-settings-file = 設定ファイルを開く

# Network pane, note under the lists. { $path } is where the list is kept; the backticks show it in the code font.
settings-network-kept-in = Concierge はこの一覧を `{ $path }` に保存しています。

# Network pane, button that reads the network settings again; keep it short.
settings-network-try-again = 再試行

# Network pane, shown when the settings couldn't be read. { $failure } is the reason.
settings-network-load-failed = ネットワーク設定を読み取れませんでした。もう一度お試しください。（{ $failure }）

# Network pane, shown while the network settings load.
settings-network-loading = ネットワーク設定を読み込み中…

# Network pane, tooltip of the button that takes a host out of a list.
settings-network-remove = 削除

# Network pane, label before the paths a Connector may read; keep it short, it has a fixed width.
settings-network-reads = 読み取り

# Network pane, label before the paths a Connector may write; keep it short, it has a fixed width.
settings-network-writes = 書き込み

# Network pane, Pictures section, the switch row's description.
settings-network-pictures-load-line = 回答がリンクしている画像を表示します。Concierge は、安全な接続で Cookie を使わずに各画像を 1 回だけ取得し、タスクと一緒に保存します。オフの間、各画像は「画像を読み込む」を選ぶまで読み込まれません。

# Network pane, Pictures section, under its heading.
settings-network-pictures-line = 回答内の画像は、フォルダ、タスクのファイル、Web から取得されます。

# Network pane, Pictures section, label of the switch row.
settings-network-pictures-load = Web から画像を読み込む

# Network pane, heading of the Pictures section.
settings-network-pictures-title = 画像

# Skills pane, shown when listing the Skills failed, before the reason.
settings-skills-waiting-failed = スキルを一覧表示できませんでした

# Skills pane, shown while the Skills load.
settings-skills-waiting-loading = スキルを読み込み中…

# Skills pane, button that starts a new Skill; keep it short.
settings-skills-new = 新規スキル

# Skills pane, heading of the section with the Skills every agent gets.
settings-skills-concierge-title = Concierge のスキル

# Skills pane, heading of the section with the skills each installed agent keeps itself.
settings-skills-harnesses-title = 各エージェント自身のスキル

# Skills pane, button that hides a refusal message; keep it short.
settings-skills-dismiss = 閉じる

# Skills pane, under a Skill's description when the Machine has several Accounts. { $account } is the Account's name.
settings-skills-in-account = { $account } 内

# Skills pane, tooltip of the button that moves a Skill to another Account.
settings-skills-move = アカウントへ移動…

# Skills pane, tooltip of the button that edits a Skill.
settings-skills-edit = 編集

# Skills pane, tooltip of the button that deletes a Skill. The dots mean a question follows.
settings-skills-delete = 削除…

# Skills pane, the editor's line under its title. name: and description: are the SKILL.md front matter keys, which stay as they are.
settings-skills-editor-line = SKILL.md の全体です。フロントマターの name: がスキル名になり、description: はエージェントがこのスキルを使うタイミングを示します。

# Skills pane, the editor's label before the Account picker.
settings-skills-account = アカウント

# Skills pane, editor button that saves the Skill; keep it short.
settings-skills-save = 保存

# Skills pane, editor button that closes the editor without saving; keep it short.
settings-skills-cancel = キャンセル

# Skills pane, the confirm button of the dialog that deletes a Skill; keep it short.
settings-skills-delete-confirm = 削除

# Storage pane, shown when measuring failed, before the reason.
settings-storage-waiting-failed = Concierge がディスクに保存しているサイズを測定できませんでした

# Storage pane, shown while the daemon measures.
settings-storage-waiting-loading = Concierge がディスクに保存しているサイズを測定中…

# Storage pane, label of the measure-again button while it measures; keep it short.
settings-storage-measuring = 測定中…

# Storage pane, label of the button that measures again; keep it short.
settings-storage-refresh = 更新

# Storage pane, button that hides the notices after a move to the trash; keep it short.
settings-storage-dismiss = 閉じる

# Storage pane, warning heading over the files the daemon kept. { $what } is a count with its noun, such as "2 files".
settings-storage-stayed = { $what }は、そのまま残りました：

# Storage pane, the cleanup row's description when no deleted Task has files left.
settings-storage-nothing-to-clean = 整理するものはありません。

# Storage pane, button that opens the question about cleaning up deleted Tasks; keep it short.
settings-storage-clean-up = 整理…

# Storage pane, label of the cleanup row.
settings-storage-deleted-files = 削除済みタスクのファイル

# Storage pane, heading of the cleanup section.
settings-storage-cleanup-title = 削除済みタスクを整理

# Storage pane, button that opens the question about removing every orphan; keep it short.
settings-storage-remove-all = すべて削除…

# Storage pane, title of the question about removing every orphan.
settings-storage-remove-orphans-title = 孤立した項目をすべて削除しますか？

# Storage pane, heading of the orphans section.
settings-storage-orphans-title = 孤立した項目

# Storage pane, heading of the speech model section.
settings-storage-speech-title = 音声モデル

# Storage pane, title of the question about cleaning up deleted Tasks.
settings-storage-cleanup-question = 削除済みタスクを整理しますか？

# Storage pane, tooltip of the button that opens a file or folder.
settings-storage-open = 開く

# Storage pane, tooltip of the button that shows a file or folder in the file manager.
settings-storage-show = ファイルマネージャーで表示

# Storage pane, tooltip of the button that moves a file or folder to the trash.
settings-storage-move-to-trash = ゴミ箱に移動

# Storage pane, title of the question before moving one file or folder to the trash. { $name } is its name.
settings-storage-move-question = 「{ $name }」をゴミ箱に移動しますか？

# Storage pane, button that opens the question about deleting the picked Tasks; keep it short.
settings-storage-delete = 削除…

# Storage pane, heading of the totals section.
settings-storage-on-disk = ディスク上

# Storage pane, small text after the total size, as in "1.2 GB in total".
settings-storage-in-total = 合計

# Storage pane, the confirm button of the question about moving files to the trash; keep it short.
settings-storage-confirm-trash = ゴミ箱に移動

# Storage pane, the confirm button of the question about deleting the picked Tasks; keep it short.
settings-storage-confirm-delete = 削除

# Storage pane, beside a Task in the delete question when the Task is already deleted.
settings-storage-deleted-already = 削除済み

# Storage pane, under the list in the trash questions. { $summary } is a count and a size, such as "3 items, 2.1 MB".
settings-storage-total = 合計：{ $summary }

# Storage pane, shown in the Tasks list when the filters match no Task.
settings-storage-no-match = 一致するタスクはありません。

# Storage pane, shown in the Tasks list when the Tasks that remain keep no files.
settings-storage-no-files = ディスクに何かを保持しているタスクはありません。

# Storage pane, shown in the Tasks list when there are no Tasks.
settings-storage-no-tasks = タスクはまだありません。

# Storage pane, heading of the Tasks section.
settings-storage-tasks-title = タスク

# Storage pane, label before the sort buttons.
settings-storage-sort-by = 並べ替え

# Storage pane, button on a deleted Task that removes it from the Sync server.
settings-storage-remove-from-server = サーバーから削除

# Storage pane, the confirm button of the question about removing a Task from the Sync server; keep it short.
settings-storage-remove = 削除

# Storage pane, small mark beside a deleted Task's title; keep it short.
settings-storage-deleted = 削除済み

# Storage pane, shown under an open Task that keeps no files.
settings-storage-nothing-on-disk = ディスク上には何もありません。

# Settings, the line under the Ensemblr Bridge page's title.
settings-view-ensemblr-intro = Concierge のタスクが Ensemblr のエージェントを起動して操作できるようにし、そのエージェントからの書き込みも受け取れるようにします。

# Settings, tooltip of the Back button in the narrow header. (Esc) is the key that does the same.
settings-view-back-tip = 戻る（Esc）

# Settings, the word before the section's name in the narrow header; keep it short.
settings-view-title = 設定

# Settings, the Back button at the top of the section list; keep it short.
settings-view-back = 戻る

## Settings, General pane: the Language section (ADR 0212).

# General pane, heading of the Language section.
settings-language-title = 言語

# General pane, the label of the row that picks the language.
settings-language-row = 言語

# General pane, the line under the Language row's label.
settings-language-description = Concierge が表示に使う言語です。

# General pane, first choice of the language picker: follow the computer's language. Other choices are language names in their own language and are not translated.
settings-language-system = システムに合わせる

# General pane, heading of the dictation section.
settings-dictation-title = 音声入力

# General pane, label of the row that picks the speech model dictation uses.
settings-dictation-model = 音声モデル
