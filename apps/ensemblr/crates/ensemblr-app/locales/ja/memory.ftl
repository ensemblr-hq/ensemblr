## Settings, Memory: what agents remember (ADR 0318).

# Under the list’s title, or in place of an empty list, while the Shared memory switch is off.
memory-off = 共有メモリがオフの間、エージェントはここを読み書きしません。

# Button that adds a memory.
memory-add = 追加

# Title of the dialog that adds a memory.
memory-add-title = メモリを追加

# Title of the dialog that edits a memory.
memory-edit-title = メモリを編集

# Button that saves the dialog.
memory-save = 保存

# Label of the field with a short name of the memory.
memory-name = 名前

# Label of the picker of the kind of memory.
memory-type = 種類

# Label of the field with one line about the memory.
memory-description = 説明

# What the empty Description field shows.
memory-description-hint = 何についての記憶かをエージェントに伝える1行

# Label of the field with the memory’s full text.
memory-text = 本文

# What the empty Text field shows.
memory-text-hint = 必要なときにエージェントが読む詳しい内容

# Label of the picker of where a memory applies.
memory-place = 適用先

# A group title and a choice: memories that every repository gets.
memory-all = すべてのリポジトリ

# Shown before the list arrives.
memory-loading = 読み込み中…

# Group title when the repository’s Project was removed.
memory-removed-project = 削除されたプロジェクト

# Menu item that opens the edit dialog.
memory-edit = 編集

# Menu item and button that moves memories elsewhere.
memory-move = 移動…

# Menu item and button that deletes a memory.
memory-delete = 削除

# Title of the question before a memory is deleted.
memory-delete-title = このメモリを削除しますか？

# Button that moves the memories.
memory-move-button = 移動

# What a picker shows before a place is chosen.
memory-choose = 選択…

# A type of memory: about the user.
memory-kind-user = あなたについて

# A type of memory: how to work, from a correction.
memory-kind-feedback = フィードバック

# A type of memory: about the work in a repository.
memory-kind-project = プロジェクト

# A type of memory: where to look something up.
memory-kind-reference = 参照先

# The tooltip of a row’s date: $kind is the type, $by who saved it.
memory-row-line = { $kind } · { $by }

# What a screen reader calls a row’s menu button. $name is the memory’s name.
memory-actions-for = { $name } の操作

# Title of the Move dialog. $count is how many memories move.
memory-move-title = { $count } 件のメモリを移動

# Why a change failed.
memory-failure-gone = このメモリは削除または移動されました。

# Why a save failed.
memory-failure-name = 名前は1行で255文字までです。

# Why a save failed.
memory-failure-description = 説明は1行で1000文字までです。

# Why a save failed.
memory-failure-text = 本文は空にできず、16 KB までです。

# Why a save failed.
memory-failure-secret = シークレットやトークンが含まれているようです。削除してから保存し直してください。

# Shown in place of the list when nothing is remembered there.
memory-empty = まだ何もありません。訂正したり、今後も守るルールを伝えたりすると、エージェントがここに保存します。

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = 未整理

# Under the Unsorted title.
memory-unsorted-line = エージェントは検索すれば見つけられるので、整理は任意です。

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
