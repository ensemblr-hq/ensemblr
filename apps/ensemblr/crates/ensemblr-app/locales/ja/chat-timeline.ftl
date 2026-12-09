## The timeline's rows, cards, notices and every failure's sentence and next step.

# A thinking block still being written.
chat-timeline-thinking = 思考中

# The working row, while the turn writes its answer.
chat-timeline-writing = 作成中

# The working row, while a call's input is being written.
chat-timeline-preparing = ツール呼び出しを準備中

# The working row, while a call of its kind runs.
chat-timeline-running-command = コマンドを実行中

# See [`RUNNING_COMMAND`].
chat-timeline-reading = 読み取り中

# See [`RUNNING_COMMAND`].
chat-timeline-editing = 編集中

# See [`RUNNING_COMMAND`].
chat-timeline-searching = 検索中

# See [`RUNNING_COMMAND`].
chat-timeline-on-the-web = Web を検索中

# See [`RUNNING_COMMAND`].
chat-timeline-subagent-at-work = サブエージェントが作業中

# The working row, when nothing says more.
chat-timeline-working = 作業中

# A prompt's menu item and button.
chat-timeline-branch = ここから分岐

# The right click menu's items.
chat-timeline-copy = コピー

chat-timeline-select-all = すべてを選択

# Under a prompt sent into a running turn.
chat-timeline-steered = エージェントの作業中に送信

# An open Subagent card with nothing to show yet.
chat-timeline-nothing-yet = まだ結果はありません。

# An open Subagent card that was stopped before it reported.
chat-timeline-stopped-early = 何も報告しないまま停止しました。

# Questions that wait.
chat-timeline-waiting-answer = 回答を待っています

# A permission request the Harness withdrew.
chat-timeline-withdrawn = 取り下げ済み

# A Question left unanswered.
chat-timeline-no-answer = 回答なし

# An interrupted turn, as a notice.
chat-timeline-you-stopped = ターンを停止しました

# The timeline, to a screen reader.
chat-timeline-timeline = タイムライン

# How the user answered a permission request. Case: ApprovalAnswer::Allow
chat-timeline-answered-allowed = 許可しました

# How the user answered a permission request. Case: ApprovalAnswer::AllowForSession
chat-timeline-answered-allowed-for-this-session = このセッションで許可しました

# How the user answered a permission request. Case: ApprovalAnswer::Deny
chat-timeline-answered-denied = 拒否しました

# What a notice says. Case: SessionNotice::Compacted
chat-timeline-notice-context-compacted = コンテキストを圧縮しました

# What a notice says. Case: SessionNotice::SteerQueued
chat-timeline-notice-your-message-waits-in = ターンが受け取れなかったため、メッセージはキューで待機しています

# What a notice says. Case: SessionNotice::PlanSubmitted
chat-timeline-notice-plan-submitted-for-your = プランをレビュー用に提出しました

# What a notice says. Case: SessionNotice::CheckpointFailed
chat-timeline-notice-this-turn-has-no = 記録できなかったため、このターンにはチェックポイントがありません

# What a notice says. Case: SessionNotice::CheckpointRestored
chat-timeline-notice-files-restored-to-an = ファイルを以前のチェックポイントに復元しました

# What a notice says. Case: SessionNotice::LinkedDirectoriesApplied
chat-timeline-notice-linked-directories-updated = リンクしたディレクトリを更新しました

# What a command's output is headed when the Harness names no command.
chat-timeline-command-output = コマンド出力

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, _, _, true)
chat-timeline-mode-change-switched-to-plan-mode = プランモードに切り替え · 離席モード オフ

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, ..)
chat-timeline-mode-change-switched-to-plan-mode-2 = プランモードに切り替え

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, true, _)
chat-timeline-mode-change-switched-to-afk-plan = 離席モードに切り替え · プランモード オフ

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, ..)
chat-timeline-mode-change-switched-to-afk = 離席モードに切り替え

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, true, _)
chat-timeline-mode-change-plan-mode-off = プランモード オフ

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, true)
chat-timeline-mode-change-afk-off = 離席モード オフ

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, false)
chat-timeline-mode-change-plan-mode-and-afk = プランモードと離席モード オフ

# The Session's Harness by name, once its summary came. Case: agent.map_or
chat-timeline-agent-name-the-agent = エージェント

# The Continue at reset switch's tooltip.
chat-timeline-continue-at-reset-tip = 上限のリセットから 30 秒後に、自動で「続行」を送信します。その前に何か送信すると、オフになります。

# A recovery's button. Case: Recovery::Retry
chat-timeline-recovery-retry = 再試行

# A recovery's button. Case: Recovery::EditPrompt
chat-timeline-recovery-edit-prompt = プロンプトを編集

# A recovery's button. Case: Recovery::ChangePermissionMode
chat-timeline-recovery-change-permission-mode = 権限モードを変更

# A recovery's button. Case: Recovery::SignIn
chat-timeline-recovery-sign-in = サインイン

# A recovery's button. Case: Recovery::SwitchModel
chat-timeline-recovery-switch-model = モデルを切り替え

# A recovery's button. Case: Recovery::NewSession
chat-timeline-recovery-new-session = 新規セッション

# A recovery's button. Case: Recovery::StatusPage
chat-timeline-recovery-open-status-page = ステータスページを開く

# A recovery's button. Case: Recovery::OpenDiagnostics
chat-timeline-recovery-open-diagnostics = 診断を開く

# A recovery's button. Case: Recovery::OpenSetup
chat-timeline-recovery-open-setup = セットアップを開く

# A recovery's button. Case: Recovery::OpenConnectors
chat-timeline-recovery-open-connectors = コネクタを開く

# A recovery's button. Case: Recovery::Restart
chat-timeline-recovery-restart = 再起動

# A recovery's button. Case: Recovery::TurnOffPlanMode
chat-timeline-recovery-turn-plan-mode-off = プランモードをオフにする

# A recovery's button. Case: Recovery::TurnOffAfk
chat-timeline-recovery-turn-afk-off = 離席モードをオフにする

# The Continue button's label while a Continue at reset is armed.
chat-timeline-continue-now = 今すぐ続行

# The empty tab's second line, before the branch it works on.
chat-timeline-works-on = 作業ブランチ

# The empty tab when no Harness can take a message.
chat-timeline-no-agent = 利用できるエージェントがありません。インストールしてサインインしてください。

# Why the user is asked. Case: AskReason::ApprovalRequired
chat-timeline-why-this-workspace-asks-before = このワークスペースでは、ツールが書き込む前に確認します。

# Why the user is asked. Case: AskReason::OutsideWorkspace
chat-timeline-why-it-would-write-outside = ワークスペースの外に書き込もうとしています。

# Why the user is asked. Case: AskReason::ConnectorAskFirst
chat-timeline-why-you-set-this-connector = このコネクタを「先に確認」に設定しています。

# The approval card's buttons.
chat-timeline-allow = 許可

chat-timeline-allow-for-session = このセッションで許可

chat-timeline-deny = 拒否

# Under a Question that takes several options.
chat-timeline-pick-several = いくつでも選べます

# The field under the options.
chat-timeline-something-else = その他…

# Opens the note.
chat-timeline-add-note = メモを追加

# The question card's buttons.
chat-timeline-decline = 断る

chat-timeline-back = 戻る

# The last step's tab.
chat-timeline-review = 確認

# After a first Esc.
chat-timeline-esc-again = もう一度 Esc を押すと断ります

# The answers didn't reach the agent.
chat-timeline-not-sent = 回答を送信できませんでした。もう一度お試しください。

# An approval's answer didn't reach the agent.
chat-timeline-approval-not-sent = 回答を送信できませんでした。もう一度選んでください。

# What the button that goes on says. Case: Next::Question
chat-timeline-next-next = 次へ

# What the button that goes on says. Case: Next::Review
chat-timeline-next-review = 確認

# What the button that goes on says. Case: Next::SendOne
chat-timeline-next-send-answer = 回答を送信

# What the button that goes on says. Case: Next::SendAll
chat-timeline-next-send-answers = 回答を送信

# What Enter does, in a key hint. Case: Next::Question
chat-timeline-enter-hint-next = 次へ

# What Enter does, in a key hint. Case: Next::Review
chat-timeline-enter-hint-review = 確認

# What Enter does, in a key hint. Case: Next::SendOne | Next::SendAll
chat-timeline-enter-hint-send = 送信

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-it-didn-t-say = 上限がいつリセットされるかは示されていません。料金プランと請求情報を確認してください。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-check-the-plan-and = 料金プランと請求情報を確認してから続行してください。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-change-the-prompt-and = プロンプトを変更して、もう一度送信してください。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-sends-the-prompt = 再試行すると、プロンプトをもう一度送信します。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-the-provider-says-why = 理由はプロバイダーが「詳細」に示しています。解消してから再試行してください。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-in-a-moment = しばらくしてから再試行してください。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-switch-to-another-model = 別のモデルに切り替えてから再試行してください。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-shorten-the-prompt-or = プロンプトを短くするか、新しいセッションを開始してください。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-picks-up-where = 「続行」で止まったところから再開できます。プロンプトを編集することもできます。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-carries-on-or = 「続行」でそのまま進めるか、再試行でプロンプトをもう一度送信できます。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-run-pi-in-a = ターミナルで pi を実行して /login と入力してから、再試行してください。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-sign-in-then-retry = サインインしてから再試行してください。

# The working row, while an MCP server's tool runs. $server is the server's name.
chat-timeline-using = { $server } を使用中
# Why a test run failed. $count is how many tests.
chat-timeline-tests-failed = { $count ->
   *[other] { $count }件のテストが失敗しました
}

# The head of a panel of Questions the user left unanswered. $total is how many.
chat-timeline-questions-left = { $total ->
   *[other] { $total }件の質問に回答しませんでした
}
# The head of a panel of Questions the user answered.
chat-timeline-questions-answered = { $total ->
   *[other] { $total }件の質問に回答しました
}
# The head of a panel of Questions with some answered. $answered of $total.
chat-timeline-questions-answered-of = { $total ->
   *[other] { $total }件中 { $answered }件の質問に回答しました
}
# The head of a panel of Questions the user dismissed.
chat-timeline-questions-dismissed = { $total ->
   *[other] { $total }件の質問を閉じました
}
# The head of a panel of Questions the agent withdrew.
chat-timeline-questions-withdrawn = { $total ->
   *[other] { $total }件の質問が取り下げられました
}

# A notice: compacting the conversation failed.
chat-timeline-compaction-failed = 会話の圧縮に失敗しました
# A notice: a Connector failed to start. $name is the Connector.
chat-timeline-connector-failed = コネクタ { $name } を起動できませんでした
# A notice: a Connector needs a sign-in. $name is the Connector.
chat-timeline-connector-needs-sign-in = コネクタ { $name } にはサインインが必要です
# A Harness warning's headline by where it came from.
chat-timeline-warning-hook = フックが問題を報告しました
chat-timeline-warning-extension = 拡張機能が問題を報告しました
chat-timeline-warning-config = 設定の警告
chat-timeline-warning-harness = エージェントからの警告
# A Harness warning with a name. $what is the headline, $name what it names.
chat-timeline-warning-named = { $what }：{ $name }

# The one notice for two or more Connectors that failed to start. $count is how many.
chat-timeline-connectors-failed = { $count }個のコネクタを起動できませんでした
# The one notice for two or more Connectors that need a sign-in. $count is how many.
chat-timeline-connectors-sign-in = { $count }個のコネクタにサインインが必要です
# The one notice for Connectors down for both reasons. $total are down, $sign_in need a sign-in, $failed failed to start.
chat-timeline-connectors-both = { $total }個のコネクタが使えません：サインインが必要 { $sign_in }個、起動に失敗 { $failed }個
# One Connector's line in the notice's Details. $name is the Connector.
chat-timeline-connector-line-sign-in = { $name }（サインインが必要）
chat-timeline-connector-line-failed = { $name }（起動に失敗）

# A goal notice. $objective is the goal.
chat-timeline-goal-set = ゴールを設定しました：{ $objective }
chat-timeline-goal-cleared = ゴールをクリアしました
chat-timeline-goal-reached = ゴールを達成しました
chat-timeline-goal-paused = ゴールを一時停止しました
chat-timeline-goal-resumed = ゴールを再開しました

# What a kind of background work is called, lowercase, inside a sentence.
chat-timeline-kind-subagent = サブエージェント
chat-timeline-kind-shell = シェルコマンド
chat-timeline-kind-monitor = モニター
chat-timeline-kind-workflow = ワークフロー
chat-timeline-kind-mcp-task = MCP タスク
# A kind of background work the app doesn't know. $name is what the Harness called it.
chat-timeline-kind-other = タスク（{ $name }）
# The line of background work that started, by kind.
chat-timeline-started-subagent = サブエージェントを開始しました
chat-timeline-started-shell = シェルコマンドを開始しました
chat-timeline-started-monitor = モニターを開始しました
chat-timeline-started-workflow = ワークフローを開始しました
chat-timeline-started-mcp-task = MCP タスクを開始しました
# The line of background work of an unknown kind that started. $name is what the Harness called it.
chat-timeline-started-other = タスクを開始しました（{ $name }）
# How a background task ended, lowercase, after its kind.
chat-timeline-outcome-completed = が完了しました
chat-timeline-outcome-stopped = が停止しました
chat-timeline-outcome-failed = が失敗しました
chat-timeline-outcome-replaced = が置き換えられました
# The line of background work that ended. $kind is its kind and $outcome how it ended, as words.
chat-timeline-background-ended = { $kind }{ $outcome }

# A failed turn's sentence. $agent is the Session's Harness, or "The agent" when unknown.
chat-timeline-failure-rate-limit = { $agent } が料金プランのレート制限に達しました。
chat-timeline-failure-billing = プロバイダーのアカウントでは、このターンの料金を支払えません。
chat-timeline-failure-refusal = モデルが回答を拒否しました。
# $status is the exit status of its process.
chat-timeline-failure-crash-status = { $agent } が停止しました。プロセスがステータス { $status } で終了しました。
chat-timeline-failure-crash-killed = { $agent } が停止しました。プロセスが強制終了されました。
chat-timeline-failure-disconnected = { $agent } がプロバイダーとの接続を失いました。
chat-timeline-failure-not-signed-in = { $agent } はサインインしていません。
chat-timeline-failure-other = ターンが失敗しました。
chat-timeline-failure-account-blocked = { $agent } のプロバイダーがこのアカウントをブロックしました。
chat-timeline-failure-provider-unavailable = { $agent } のプロバイダーが利用できません。
chat-timeline-failure-invalid-request = プロバイダーがリクエストを拒否しました。
chat-timeline-failure-model-unavailable = このアカウントではそのモデルを利用できません。
chat-timeline-failure-context-full = 会話がモデルのコンテキストウィンドウに収まらなくなりました。
# The sentence for a turn that hit a limit.
chat-timeline-limit-output = モデルがこのターンの出力上限に達しました。
chat-timeline-limit-turns = { $agent } がターン数の上限に達しました。
chat-timeline-limit-spend = { $agent } がこのターンの利用額の上限に達しました。
chat-timeline-limit-attempts = { $agent } が試行回数を使い切りました。
# The sentence for a turn that was cancelled.
chat-timeline-cancelled-harness = { $agent } がターンをキャンセルしました。
chat-timeline-cancelled-hook = フックがターンを停止しました。
# The second line of a rate-limit row whose reset has passed. $time is a clock time.
chat-timeline-reset-passed = { $time } にリセットされました。

# A tool call the daemon refused without asking, and why. $tool is the tool.
chat-timeline-refused-read-only = { $tool } を拒否しました：このワークスペースは読み取り専用です。
chat-timeline-refused-plan-mode = { $tool } を拒否しました：プランモードがオンのため、読み取りしかできません。
chat-timeline-refused-unvouched = { $tool } を拒否しました：Ensemblr はこのツールを保証できません。
chat-timeline-refused-afk = { $tool } を拒否しました：離席モードがオンのため、あなたの回答を待てませんでした。
chat-timeline-refused-afk-history = { $tool } を拒否しました：離席モードがオンで、この操作はマージまたは履歴の書き換えにあたります。
chat-timeline-refused-compute-queue = { $tool } を拒否しました：重いコマンドは計算キューで実行する必要があります。
chat-timeline-refused-harness-launch = { $tool } を拒否しました：エージェントは別のエージェントを Ensemblr のセッションとして起動する必要があります。
chat-timeline-refused-linked-directory = { $tool } を拒否しました：リンクしたディレクトリは読み取り専用です。
chat-timeline-refused-other-worktree = { $tool } を拒否しました：子ワークツリーのエージェントは自分のワークツリー内にしか書き込めません。
chat-timeline-refused-not-planning = { $tool } を拒否しました：プランモードがオフです。
chat-timeline-refused-plan-enter = { $tool } を拒否しました：プランモードをオンにできるのはあなただけです。
chat-timeline-refused-descendant = { $tool } を拒否しました：プランの提出や質問ができるのはメインのエージェントだけです。
chat-timeline-refused-unreachable = { $tool } を拒否しました：Ensemblr が確認できませんでした。
chat-timeline-refused-connector-off = { $tool } を拒否しました：このセッションではそのコネクタをオフにしています。
chat-timeline-refused-unanswered = { $tool } を拒否しました：時間内に回答がありませんでした。

# The rule that refused a tool, as the Details of its row name it.
chat-timeline-rule-read-only = 権限モード：読み取り専用
chat-timeline-rule-plan-mode = このセッションでプランモードがオンでした
chat-timeline-rule-unvouched = Ensemblr が保証していないツール
chat-timeline-rule-afk = このセッションで離席モードがオンでした
chat-timeline-rule-afk-history = 離席モードはマージと履歴の書き換えを拒否します
chat-timeline-rule-compute-queue = 重いコマンドは計算キューで実行されます
chat-timeline-rule-harness-launch = エージェントは別のエージェントを Ensemblr のセッションとして起動します
chat-timeline-rule-linked-directory = リンクしたディレクトリは読み取り専用です
chat-timeline-rule-other-worktree = 子ワークツリーのエージェントは自分のワークツリー内にしか書き込めません
chat-timeline-rule-not-planning = プランモードがオフです。プランは提出できません
chat-timeline-rule-plan-enter = プランモードをオンにできるのはユーザーだけです
chat-timeline-rule-descendant = プランの提出やユーザーへの質問ができるのはメインのエージェントだけです
chat-timeline-rule-unreachable = デーモンが呼び出しを確認できませんでした
chat-timeline-rule-connector-off = このセッションでは、ツールのコネクタがオフです
chat-timeline-rule-unanswered = 承認がタイムアウトしました
# The Details line naming that rule. $rule is one of the lines above.
chat-timeline-rule = ルール：{ $rule }

# The empty tab's first line. $agent is the Harness.
chat-timeline-new-chat = { $agent } との新規チャット
# The approval card's title. $agent is the Harness, or "The agent". $tool is the tool.
chat-timeline-wants-to-use = { $agent } が { $tool } を使おうとしています
# Which of the waiting requests or Questions shows, such as "1 of 3"; keep it short.
chat-timeline-position = { $index } / { $of }
# The question card's title with one Question. $agent is the Harness, or "The agent".
chat-timeline-has-a-question = { $agent } から質問があります
# The note field's placeholder. $agent is the Harness.
chat-timeline-note-for = { $agent } へのメモ…
# The note field's placeholder when no Harness is known.
chat-timeline-note-for-agent = エージェントへのメモ…
# A Question's step whose header is too long for a tab; keep it short. $number counts from 1.
chat-timeline-step-title = 質問 { $number }
# The review's progress when every question is answered.
chat-timeline-all-answered = すべて回答済み
# The review's progress, such as "2 of 3 answered".
chat-timeline-answered-count = { $of }件中 { $answered }件回答済み
# The key hint under a Question: the keys that choose, such as "↑↓ 1-4". $max is the highest number key.
chat-timeline-choose-keys = ↑↓ 1-{ $max }
# The key hint under a Question that takes several options: what the keys do.
chat-timeline-choose-toggle = 切り替え
# The key hint under a Question that takes one option: what the keys do.
chat-timeline-choose-choose = 選択

# A search call's target. $pattern is what it searched for, $path where.
chat-timeline-grep-in = { $path } 内の { $pattern }
# The last line of a long tool input cut short. $count is how many lines are left out.
chat-timeline-input-more-lines = { $count ->
   *[other] … ほか { $count }行
}
# A call row's sentence when it failed without saying why. $verb is the call's verb, such as Read.
chat-timeline-verb-failed = { $verb } に失敗しました
# A background task row's tooltip. $id is the task's id.
chat-timeline-task-tip = タスク { $id }
# Why a worktree merge was refused, as a clause inside the sentence about the merge.
chat-timeline-worktree-why-conflicts = ルートと競合するため
chat-timeline-worktree-why-child-dirty = 未コミットの変更があるため
chat-timeline-worktree-why-root-dirty = ルートに未コミットの変更があるため
chat-timeline-worktree-why-child-busy = 中のセッションがまだ作業中のため
chat-timeline-worktree-why-nothing-to-merge = マージするものがないため
chat-timeline-worktree-why-git-too-old = この git が古すぎるため
chat-timeline-worktree-why-not-live = すでに有効ではないため
chat-timeline-worktree-why-failed = 失敗したため
chat-timeline-tool-read = 読み取り：{ $target }
chat-timeline-tool-write = 書き込み：{ $target }
chat-timeline-tool-edit = 編集：{ $target }
chat-timeline-tool-patch = パッチ適用：{ $target }
chat-timeline-tool-bash = Bash：{ $target }
chat-timeline-tool-grep = テキスト検索：{ $target }
chat-timeline-tool-glob = ファイル名検索：{ $target }
chat-timeline-tool-list = 一覧表示：{ $target }
chat-timeline-tool-fetch = 取得：{ $target }
chat-timeline-tool-search = Web 検索：{ $target }
chat-timeline-tool-subagent = サブエージェント：{ $target }
chat-timeline-tool-tasks = タスクリスト

# A file's right click menu: a tool line's, or an opened picture's.
chat-timeline-open-in-tab = タブで開く
chat-timeline-open-diff-in-tab = 差分をタブで開く
chat-timeline-open-in-image-viewer = 画像ビューアで開く
chat-timeline-show-in-folder = フォルダで表示
