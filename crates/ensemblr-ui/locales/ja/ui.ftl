## The timeline: durations, counts, the work line, an answer's actions, picture placeholders and shell lines.

# A call that waits for the user's answer, beside its diamond. Keep it short.
ui-timeline-waiting-for-you = 回答待ち

# How long a call took, under a second: less than a tenth of a second. "s" is seconds. Keep it short.
ui-timeline-duration-under-a-tenth = 0.1秒未満

# How long a call took under ten seconds, one decimal: "0.4s". $secs is whole seconds, $tenth one digit. Keep it short.
ui-timeline-duration-tenths = { $secs }.{ $tenth }秒

# How long a call took under a minute: "12s". Keep it short.
ui-timeline-duration-seconds = { $secs }秒

# How long a call took under an hour: "2m 11s" (minutes, seconds). Keep it short.
ui-timeline-duration-minutes = { $minutes }分{ $secs }秒

# How long a call took an hour or more: "1h 2m" (hours, minutes). Keep it short.
ui-timeline-duration-hours = { $hours }時間{ $minutes }分

# A turn's running clock under a minute: "12s". Keep it short.
ui-timeline-elapsed-seconds = { $secs }秒

# A turn's running clock under an hour: "3m 05s". $secs is padded to two digits. Keep it short.
ui-timeline-elapsed-minutes = { $minutes }分{ $secs }秒

# A turn's running clock of an hour or more: "1h 02m". $minutes is padded to two digits. Keep it short.
ui-timeline-elapsed-hours = { $hours }時間{ $minutes }分

# A count of tool calls in a work line: "4 tool calls".
ui-timeline-tool-calls = { $count ->
   *[other] ツール呼び出し{ $count }件
}

# A count of a sub-agent's steps: "14 steps".
ui-timeline-steps = { $count ->
   *[other] { $count }ステップ
}

# A diff summary's head over the changed files: "3 files changed".
ui-timeline-files-changed = { $count ->
   *[other] { $count }件のファイルを変更
}

# The control under a folded file grid. With exactly two files it says both.
ui-timeline-show-all-files = { $count ->
    [2] 両方のファイルを表示
   *[other] { $count }個のファイルをすべて表示
}

# The chip that ends a folded diff summary's row, for the files left out: "9 more". No "+", which would read as an added-lines count. Keep it short.
ui-timeline-more-files = 他{ $count }件

# The control under a file grid shown whole, which folds it again. Keep it short.
ui-timeline-show-fewer = 一部のみ表示

# The tooltip of a file grid's controls once it shows whole.
ui-timeline-fold-files = 最初の行まで折りたたむ

# A settled turn's work line: "Worked for 9s · 4 tool calls". $time is a stopwatch time, $calls the tool-call count.
ui-timeline-worked = 作業時間 { $time } · { $calls }

# What failed on the way, after the work line's headline: "1 failed". Keep it short.
ui-timeline-failed = { $count }件失敗

# What an image read's placeholder says while its picture is found.
ui-timeline-loading = 読み込み中…

# A picture's size in pixels: "1920 × 1080".
# Same as English.
ui-timeline-pixels = { $width } × { $height }

# A thinking block's line once it is done and its length isn't known.
ui-timeline-thought = 思考

# A thinking block's line once it is done: "Thought for 12s". $time is a duration.
ui-timeline-thought-for = 思考時間 { $time }

# A sub-agent card's facts: "14 steps · 2m 11s". $steps is the step count, $time a stopwatch time.
# Same as English.
ui-timeline-sub-agent-facts = { $steps } · { $time }

# The tooltip of the Stop button on a running Subagent's row, which stops that one alone.
ui-timeline-stop-sub-agent = このサブエージェントを停止

# The button on the line of a shell command that holds the turn: the command goes on beside the conversation.
ui-timeline-move-to-background = バックグラウンドに移動
# The tooltip of that button: what a press does.
ui-timeline-move-to-background-tip = コマンドは実行を続け、エージェントは作業を進めます。

# The task list's line: "Tasks · 3 of 7 done".
ui-timeline-tasks = タスク · { $all }件中{ $done }件完了

# A test run's line when nothing failed: "612 passed".
ui-timeline-tests-passed = { $passed }件成功

# A test run's line when some failed: "612 passed · 2 failed".
ui-timeline-tests-passed-failed = { $passed }件成功 · { $failed }件失敗

# A rate limit's line while it counts down: "Resets in 1:42:10". $left is the countdown clock.
ui-timeline-resets-in = リセットまで { $left }

# What an answer cut short by a stop ends with.
ui-timeline-stopped = 完了前に停止しました。

# What a prompt on its way says under it.
ui-timeline-sending = 送信中…

# The label over a call's raw input in the plain preset. Keep it short.
ui-timeline-details = 詳細

# The label over an opened call's input. Keep it short.
ui-timeline-input = 入力

# The label over an opened call's output. Keep it short.
ui-timeline-output = 出力

# What a call cut to its start says under it.
ui-timeline-shown-first = 先頭の 2 KB を表示しています。

# A long prompt's way to the rest. Keep it short.
ui-timeline-show-more = もっと見る

# A long prompt's way back to its start. Keep it short.
ui-timeline-show-less = 折りたたむ

# The final answer's copy button. Keep it short.
ui-timeline-copy = コピー

# The final answer's copy button once pressed. Keep it short.
ui-timeline-copied = コピーしました

# The final answer's menu row that copies it without Markdown.
ui-timeline-copy-plain = プレーンテキストとしてコピー

# The tooltip of the final answer's menu of other ways to copy.
ui-timeline-more-copy = ほかのコピー方法

# A checkpoint's action, which restores the chat to it. Keep it short.
ui-timeline-restore = 復元

# The tooltip of Restore on a diff summary's head: what the press does to the files.
ui-timeline-restore-tip = ファイルをこのターン前の状態に戻す

# A branchable prompt's action. Keep it short.
ui-timeline-branch = ここから分岐

# The tooltip of a prompt's branch action: what the press makes.
ui-timeline-branch-tip = ここから分岐：このプロンプトまでのチャットを引き継ぐ、新しいセッションブランチを作ります

# The accessible description of a prompt's branch action.
ui-timeline-branch-description = このプロンプトまでのチャットを引き継ぐセッションブランチを、新しいタブで開きます

# Shown when a Session branch didn't open, before the reason.
ui-timeline-branch-failed = ここから分岐できませんでした

# Asks again for a Session branch that didn't open. Keep it short.
ui-timeline-try-again = 再試行

# The tooltip and accessible name of a control that focuses the chat tab called $title.
ui-timeline-focus-tab = { $title } に移動
ui-timeline-open-in-tab = タブで開く
ui-timeline-open-file-in-tab = { $path } をタブで開く

# What a Question the user left unanswered says in an answered-questions panel.
ui-timeline-no-answer = 回答なし

# A picture placeholder's reason when the file is gone.
ui-timeline-picture-no-file = そのようなファイルはありません。

# A picture placeholder's reason when the picture is past the size caps.
ui-timeline-picture-too-large = 大きすぎてプレビューできません。

# A picture placeholder's reason when the file doesn't decode.
ui-timeline-picture-unreadable = 画像として読み取れませんでした。

# A picture placeholder's reason when what came back was a link, not a picture.
ui-timeline-picture-not-a-picture = 画像ではありません。

# A shell call's whole line while it runs: "Running git status". $target is the command's name.
ui-timeline-shell-running = { $target } を実行中

# A shell call's whole line once done: "Ran git status". $target is the command's name.
ui-timeline-shell-ran = { $target } を実行しました

# A shell call's whole line while it runs, when its command can't be summed up.
ui-timeline-shell-running-a-command = コマンドを実行中

# A shell call's whole line once done, when its command can't be summed up.
ui-timeline-shell-ran-a-command = コマンドを実行しました
## Timeline: how the Session's tool calls, file tiles and sub-agent cards draw.

# Hover tip on an opened image read's picture preview; says what a click does.
ui-timeline-draw-open-picture = 画像ビューアで開く

# Small label over a sub-agent card's result when the sub-agent's call was refused; also over a tool line's refused result. Keep it to one word.
ui-timeline-draw-refused = 拒否

# Small label over a sub-agent card's result when the call succeeded. Keep it to one word.
ui-timeline-draw-result = 結果

# Small label on a tool line whose call the user stopped. Keep it to one word.
ui-timeline-draw-stopped = 停止

# Tooltip of the chevron button on a file card that folds the first lines of the file away.
ui-timeline-draw-hide-first-lines = 最初の行を隠す

# Tooltip of the chevron button on a file card that unfolds the first lines of the file.
ui-timeline-draw-show-first-lines = 最初の行を表示

# Label of the quiet button on an opened Markdown file's card while the source shows; it switches to the formatted view. Keep it short.
ui-timeline-draw-formatted = 整形

# Tooltip of the "Formatted" button.
ui-timeline-draw-show-formatted = 整形して表示

# Label of the quiet button on an opened Markdown file's card while the formatted view shows; it switches to the source. Keep it short.
ui-timeline-draw-source = ソース

# Tooltip of the "Source" button.
ui-timeline-draw-show-source = ソースを表示

# Muted note under a file card's first lines, saying the card shows only the start of the file.
ui-timeline-draw-showing-start = 冒頭のみ表示しています。全体を読むには、ファイルを開いてください。
## Dictation: the microphone button, its status line and the speech-model download. Model picker: the composer's model chooser.

# Composer status line, before the first speech-model download. { $size } is the model's size, such as "503 MB".
ui-dictation-download-question = { $size } の音声モデルをダウンロードしますか？ モデルはこのマシンに保存されます。

# The speech model's name in Settings. A product name; keep it as it is.
# Same as English.
ui-dictation-model-cohere = Cohere Transcribe 2 Nano

# The line under that name: every language the model hears.
ui-dictation-model-cohere-about = アラビア語、中国語、オランダ語、英語、フランス語、ドイツ語、ギリシャ語、イタリア語、日本語、韓国語、ポーランド語、ポルトガル語、スペイン語、ベトナム語。

# The other speech model's name in Settings. "Whisper" is a product name.
# Same as English.
ui-dictation-model-whisper = Whisper base

# The line under that name.
ui-dictation-model-whisper-about = 英語のみ。

# Status line while a recording is transcribed.
ui-dictation-transcribing = 文字起こし中…

# Status line while the microphone starts.
ui-dictation-starting = マイクを起動中…

# Tooltip of the microphone button when another composer is dictating.
ui-dictation-tip-in-use = 別のコンポーザーで音声入力を使用中です

# Tooltip of the microphone button while recording. Enter is a key name.
ui-dictation-tip-finish = 音声入力を終了（Enter）

# Tooltip of the microphone button while the microphone starts. Esc is a key name.
ui-dictation-tip-stop = マイクを停止（Esc）

# Tooltip of the microphone button when idle.
ui-dictation-tip-dictate = 音声入力

# Button in the status line that dismisses the download question; keep it short.
ui-dictation-not-now = 今はしない

# Button in the status line that starts the speech-model download; keep it short.
ui-dictation-download = ダウンロード

# Status line while this composer downloads the speech model.
ui-dictation-downloading = 音声モデルをダウンロード中…

# Same, with progress. $progress is like "12 of 78 MB".
ui-dictation-downloading-progress = 音声モデルをダウンロード中… { $progress }

# Status line while another composer downloads the speech model.
ui-dictation-downloading-elsewhere = 別のダウンロードで音声モデルを取得中です…

# Same, with progress. $progress is like "12 of 78 MB".
ui-dictation-downloading-elsewhere-progress = 別のダウンロードで音声モデルを取得中です… { $progress }

# Button that stops the speech-model download; keep it short.
ui-dictation-cancel = キャンセル

# Status line while recording; the elapsed time follows it.
ui-dictation-listening = 聞き取り中

# Hint beside the recording time. Enter and Esc are key names.
ui-dictation-listening-keys = Enter で完了 · Esc でキャンセル

# Tooltip of the button that closes a dictation error.
ui-dictation-close = 閉じる

# Download progress in megabytes. $downloaded and $total are whole numbers.
ui-dictation-progress = { $downloaded } / { $total } MB

# A size in megabytes. $megabytes is a whole number.
# Same as English.
ui-dictation-size = { $megabytes } MB

# Model picker: placeholder of the search field.
ui-model-picker-search = モデルを検索

# Model picker: tooltip of the Favorites tab in the rail.
ui-model-picker-favorites = お気に入り

# Model picker: heading of the thinking-levels column.
ui-model-picker-thinking = 思考

# Model picker: tag on a model's default thinking level; keep it short.
ui-model-picker-default = デフォルト

# Model picker: title of the empty Favorites tab.
ui-model-picker-no-favorites = お気に入りはまだありません

# Model picker: the line under the empty Favorites title.
ui-model-picker-no-favorites-line = モデルにスターを付けると、ここに表示されます。

# Model picker: shown in the levels column for a model without thinking levels.
ui-model-picker-no-levels = このモデルには思考レベルがありません。

# Model picker footer: the normal-speed segment; keep it short.
ui-model-picker-standard = 標準

# Model picker footer: the fast-mode segment; keep it short.
ui-model-picker-fast = 高速

# Model picker: tooltip of an unstarred model's star.
ui-model-picker-star = お気に入りに追加

# Model picker: tooltip of a starred model's star.
ui-model-picker-unstar = お気に入りから削除

# Model picker: a Harness tab with no models yet. $harness is the Harness name.
ui-model-picker-no-models = { $harness } のモデルは、起動後に表示されます

# Model picker: the list when the search matches nothing. $query is what the user typed.
ui-model-picker-no-match = 「{ $query }」に一致するモデルはありません
## Shared parts: Markdown chrome (charts, pictures, tables, code), command boxes, dialogs, composer frame

# Under a chart block whose JSON could not be drawn.
ui-markdown-chart-undrawn = このグラフを描画できませんでした。

# Chart toolbar button that switches to the numbers as a table; keep it short.
ui-markdown-chart-view-data = データを表示

# Tooltip of the "View data" button.
ui-markdown-chart-view-data-tip = 数値を表で表示します

# Chart toolbar button, shown while the table is open, that goes back to the chart; keep it short.
ui-markdown-chart-view-chart = グラフを表示

# Tooltip of the "View chart" button.
ui-markdown-chart-view-chart-tip = グラフを再表示します

# Tooltip of the chart's copy button: copies the chart's numbers.
ui-markdown-chart-copy-data = データをコピー

# Tooltip of the chart's copy button right after it copied.
ui-markdown-chart-copied = コピーしました

# Button on a picture placeholder that loads a picture from the web; keep it short.
ui-markdown-picture-load-image = 画像を読み込む

# Placeholder text while a picture is on its way.
ui-markdown-picture-loading = 読み込み中…

# Tooltip of the play button over a video preview: opens the video in the user's player.
ui-markdown-picture-play = 動画プレーヤーで再生

# Tooltip of a picture preview: opens the file in the user's image viewer.
ui-markdown-picture-open = 画像ビューアで開く

# Placeholder reason when the app draws no pictures from the web or files.
ui-markdown-media-not-shown = ここではまだ画像を表示できません。

# Tooltip of a table's copy button right after it copied.
ui-markdown-table-copied = コピーしました

# Tooltip of a table's copy button: copies the table as Markdown.
ui-markdown-table-copy = 表をコピー

# Label and tooltip of a code block's copy button right after it copied; keep it short.
ui-markdown-code-copied = コピーしました

# Tooltip of a code block's copy button.
ui-markdown-code-copy = コードをコピー

# Tooltip of the copy icon inside a box that holds a terminal command.
ui-commands-copy-command = コマンドをコピー

# Tooltip of the copy icon inside a box that holds a short code, such as a one-time sign-in code.
ui-commands-copy-code = コードをコピー

# Italic note under a warning when a question was left without an answer.
ui-parts-no-answer = 回答なし

# Tooltip of a dialog's close button.
ui-dialog-close = 閉じる

# Hint the composer frame shows while files are dragged over it.
ui-composer-drop = ドロップして添付

# Text of a dialog's Cancel button. Keep it short.
ui-dialog-cancel = キャンセル

# A Connector's setting: the agent uses it. Keep it short.
ui-setting-allowed = 許可

# A Connector's setting: every call asks first. Keep it short.
ui-setting-ask-first = 先に確認

# A Connector's setting: the agent doesn't get it. Keep it short.
ui-setting-off = オフ

# The Sandboxed Access level's name. Keep it short.
ui-access-sandboxed = サンドボックス

# The Folder access Access level's name. Keep it short.
ui-access-folder-access = フォルダアクセス

# The Home access Access level's name. Keep it short.
ui-access-home-access = ホームアクセス

# The Full access Access level's name. Keep it short.
ui-access-full-access = フルアクセス

# The Browser control Grant's name. Keep it short.
ui-grant-browser-control = ブラウザ操作

# The Computer use Grant's name. Keep it short.
ui-grant-computer-use = コンピューター操作

# A thinking level's name: Low. Keep it short.
ui-thinking-low = 低

# A thinking level's name: Medium. Keep it short.
ui-thinking-medium = 中

# A thinking level's name: High. Keep it short.
ui-thinking-high = 高

# A thinking level's name: Extra high. Keep it short.
ui-thinking-extra-high = 超高

# A thinking level's name: Max. Keep it short.
ui-thinking-max = 最大

## About's trade mark row.

# The row's label in About. Keep it short.
ui-trade-mark-label = 商標

# The row's value. $number is the mark's number in the EU register, $owner its owner's name. Name the EU, and never use the ® symbol.
ui-trade-mark-notice = Ensemblr は { $owner } の欧州連合登録商標です（登録番号 { $number }）。

# Why signing in to Claude Code failed. `claude auth login` is a command: keep it as it is.
# Its program, $program, is in none of the $directories directories searched.
ui-claude-sign-in-not-found = { $directories } 個のディレクトリを探しましたが、{ $program } が見つかりませんでした。
# Its program, the file $program, couldn't be started. $detail is the system's own message.
ui-claude-sign-in-not-launched = { $program } を実行できませんでした: { $detail }
# It ended with an exit code, having printed $said last.
ui-claude-sign-in-exited-saying = サインインが完了しませんでした。もう一度お試しください。 (claude auth login、終了コード { $code }: { $said })
# It ended with an exit code and printed nothing.
ui-claude-sign-in-exited = サインインが完了しませんでした。もう一度お試しください。 (claude auth login、終了コード { $code })
# It was stopped, having printed $said last.
ui-claude-sign-in-stopped-saying = サインインが完了しませんでした。もう一度お試しください。 (claude auth login は停止されました: { $said })
# It was stopped and had printed nothing.
ui-claude-sign-in-stopped = サインインが完了しませんでした。もう一度お試しください。 (claude auth login は停止されました)
# Nobody finished in the browser in time.
ui-claude-sign-in-timed-out = { $minutes } 分以内にサインインが完了しなかったため、待機を終了しました。
# Ensemblr can't tell how it ended. $detail is the system's own message.
ui-claude-sign-in-lost-track = サインインの状態を確認できなくなりました: { $detail }
