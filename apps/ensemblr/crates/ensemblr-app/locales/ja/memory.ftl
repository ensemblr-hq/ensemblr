## Settings, Memory: what agents remember (ADR 0318).

# Label of the Shared memory switch.
memory-switch = 共有メモリ

# Under that label: what the switch does.
memory-switch-line = Claude Code、Codex、Pi がフリート全体で1つのメモリを共有します。オフにすると、それぞれが自分のメモリに戻ります。

# Under the switch while it is off.
memory-restart = すでに実行中のチャットは、再起動するまで使い続けます。

# On a repository’s page while the switch is off.
memory-off = 共有メモリはオフです。

# In place of an empty list under All repositories while the switch is off.
memory-nothing = まだ何もありません。

# Button that adds a memory.
memory-add = 追加

# Title of the dialog that adds a memory.
memory-add-title = メモリを追加

# Title of the dialog that edits a memory.
memory-edit-title = メモリを編集

# Button that saves the dialog.
memory-save = 保存

# Label of the field with one line that says what to remember.
memory-summary = 要約

# What the empty Summary field shows.
memory-summary-hint = エージェントに何を覚えてもらいますか？

# Label of the field with the memory’s full text.
memory-details = 詳細（任意）

# What the empty Details field shows.
memory-details-hint = ほかにエージェントが知っておくべきことは？

# Label of the picker of where a memory applies.
memory-place = 適用先

# A group title and a choice: memories that every repository gets.
memory-all = すべてのリポジトリ

# The choice and the timeline word for the repository at hand.
memory-this-repository = このリポジトリ

# On a repository’s page while no repository is picked.
memory-no-repository = リポジトリが選択されていません。

# Shown before the list arrives.
memory-loading = 読み込み中…

# Menu item that opens the edit dialog.
memory-edit = 編集

# Menu item and button that moves memories elsewhere.
memory-move = 移動…

# Menu item and button that deletes a memory.
memory-delete = 削除

# Title of the question before a memory is deleted.
memory-delete-title = このメモリを削除しますか？

# What a screen reader calls a row’s menu button. $name is the memory’s summary.
memory-actions-for = { $name } の操作

# Why a change failed.
memory-failure-gone = このメモリは削除または移動されました。

# Why a save failed.
memory-failure-description = 要約は1行で1000文字までです。

# Why a save failed.
memory-failure-text = 詳細は 16 KB までです。

# Why a save failed.
memory-failure-secret = シークレットやトークンが含まれているようです。削除してから保存し直してください。

# Shown in place of the list when nothing is remembered there.
memory-empty = まだ何もありません。訂正したり、今後も守るルールを伝えたりすると、エージェントがここに保存します。

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = 未整理

# Under the Unsorted title: where these came from, and that sorting them is optional.
memory-unsorted-line = どのリポジトリにも一致しない以前の Claude Code のフォルダから取り込んだものです。エージェントは検索すれば見つけられるので、ここに置いたままでかまいません。

# The same line while the Shared memory switch is off.
memory-unsorted-line-off = どのリポジトリにも一致しない以前の Claude Code のフォルダから取り込んだものです。

# Button on the Unsorted row. $count is how many memories it holds.
memory-count = { $count } 件のメモリ

# Who saved a row and when: $who is a product name such as Claude Code, or memory-you; $when such as "2 days ago".
memory-by = { $who }、{ $when }

# The user, as the one who saved a memory.
memory-you = あなた

# Who saved a row that was brought in from a Harness’s own memory files.
memory-imported = 読み込み

# Shown when the daemon that keeps the memories doesn’t answer.
memory-unanswered = Ensemblr のデーモンが応答しないため、メモリの読み取りも変更もできません。

# What a screen reader calls a group’s Move to… button. $folder is its name.
memory-move-folder = { $folder } をすべて移動
