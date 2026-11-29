## Why a turn failed or a Session didn't start: one short phrase per failure, shared by the row, the tab tooltip and the notification, and the words of Continue at reset.

# The switch on a rate limit's row.
chat-problems-continue-at-reset = リセット時に続行

# Under a prompt the daemon sent at the reset for the user's switch.
chat-problems-sent-at-reset = リセット時に送信しました

# Under a prompt the daemon sent at the reset for AFK.
chat-problems-sent-by-afk = 離席モードがリセット時に送信しました

# A Session that never answered, in the start block's second sentence. The line under a prompt that wasn't sent while the start block says why.
chat-problems-not-sent-yet = 未送信

chat-problems-never-answered = まだ応答がありません。

# The disclosure under a failure, a notice and a start block.
chat-problems-details = 詳細

# The toggle of a running sign-in's output, apart from the failure's own Details.
chat-problems-sign-in-output = サインインの出力

# Retry's label, disabled, while the start it began runs.
chat-problems-starting = 開始中…

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::RateLimit
chat-problems-phrase-hit-a-rate-limit = レート制限に達しました

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Billing
chat-problems-phrase-stopped-on-billing = 課金の問題で停止しました

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::NotSignedIn
chat-problems-phrase-lost-its-sign-in = サインインが切れました

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Refusal
chat-problems-phrase-declined = 拒否されました

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Interrupted
chat-problems-phrase-was-stopped = 停止されました

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Crash
chat-problems-phrase-crashed = クラッシュしました

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Disconnected
chat-problems-phrase-lost-its-connection = 接続が切れました

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Other
chat-problems-phrase-failed = 失敗しました

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::AccountBlocked
chat-problems-phrase-account-blocked = アカウントがブロックされています

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::ProviderUnavailable
chat-problems-phrase-provider-unavailable = プロバイダーが利用できません

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::InvalidRequest
chat-problems-phrase-request-rejected = リクエストが拒否されました

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::ModelUnavailable
chat-problems-phrase-model-unavailable = モデルが利用できません

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::ContextFull
chat-problems-phrase-ran-out-of-context = コンテキストを使い切りました

# What a turn that hit `limit` is, in a few words. Case: Limit::Output
chat-problems-limit-phrase-hit-its-output-limit = 出力の上限に達しました

# What a turn that hit `limit` is, in a few words. Case: Limit::Turns
chat-problems-limit-phrase-hit-its-turn-limit = ターン数の上限に達しました

# What a turn that hit `limit` is, in a few words. Case: Limit::Spend
chat-problems-limit-phrase-hit-its-spend-limit = 利用額の上限に達しました

# What a turn that hit `limit` is, in a few words. Case: Limit::Attempts
chat-problems-limit-phrase-ran-out-of-attempts = 試行回数を使い切りました

# What a turn cancelled `by` someone is, in a few words. Case: CancelledBy::Harness
chat-problems-cancelled-phrase-was-cancelled = キャンセルされました

# What a turn cancelled `by` someone is, in a few words. Case: CancelledBy::Hook
chat-problems-cancelled-phrase-stopped-by-a-hook = フックにより停止しました

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::RateLimit
chat-problems-mark-failed-rate-limited = 失敗：レート制限

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Refusal
chat-problems-mark-failed-the-model-refused = 失敗：モデルが拒否

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Crash
chat-problems-mark-failed-the-agent-crashed = 失敗：エージェントがクラッシュ

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Disconnected
chat-problems-mark-failed-lost-its-connection = 失敗：接続切れ

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Billing
chat-problems-mark-failed-billing = 失敗：課金の問題

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Interrupted
chat-problems-mark-stopped = 停止

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::NotSignedIn
chat-problems-mark-failed-not-signed-in = 失敗：未サインイン

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Other
chat-problems-mark-failed = 失敗

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::AccountBlocked
chat-problems-mark-failed-account-blocked = 失敗：アカウントのブロック

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::ProviderUnavailable
chat-problems-mark-failed-provider-unavailable = 失敗：プロバイダーが利用不可

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::InvalidRequest
chat-problems-mark-failed-request-rejected = 失敗：リクエスト拒否

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::ModelUnavailable
chat-problems-mark-failed-model-unavailable = 失敗：モデルが利用不可

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::ContextFull
chat-problems-mark-failed-out-of-context = 失敗：コンテキスト不足

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::LimitReached
chat-problems-mark-failed-hit-a-limit = 失敗：上限に到達

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Cancelled
chat-problems-mark-failed-cancelled = 失敗：キャンセル

# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::NotSignedIn
chat-problems-problem-phrase-lost-its-sign-in = サインインが切れました

# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::Directory
chat-problems-problem-phrase-can-t-open-its = フォルダを開けません

# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::Program
chat-problems-problem-phrase-can-t-run-its = エージェントを実行できません

# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::Unready  | StartCause::Unknown
chat-problems-problem-phrase-didn-t-start = 起動しませんでした

# What a Session whose Harness didn't start or resume is, in a few words. Case: ResumeProblem::NotFound
chat-problems-problem-phrase-lost-its-conversation = 会話が失われました

# What a Session whose Harness didn't start or resume is, in a few words. Case: ResumeProblem::Refused
chat-problems-problem-phrase-couldn-t-resume = 再開できませんでした

# What a mark says for a Session that didn't start or resume. Case: StartCause::NotSignedIn
chat-problems-problem-mark-failed-not-signed-in = 失敗：未サインイン

# What a mark says for a Session that didn't start or resume. Case: StartCause::Directory
chat-problems-problem-mark-failed-can-t-open = 失敗：フォルダを開けません

# What a mark says for a Session that didn't start or resume. Case: StartCause::Program
chat-problems-problem-mark-failed-can-t-run = 失敗：エージェントを実行できません

# What a mark says for a Session that didn't start or resume. Case: StartCause::Unready  | StartCause::Unknown
chat-problems-problem-mark-failed-didn-t-start = 失敗：起動しませんでした

# What a mark says for a Session that didn't start or resume. Case: ResumeProblem::NotFound
chat-problems-problem-mark-failed-lost-its-conversation = 失敗：会話が失われました

# What a mark says for a Session that didn't start or resume. Case: ResumeProblem::Refused
chat-problems-problem-mark-failed-couldn-t-resume = 失敗：再開できませんでした

# The line under the start block's sentence: what to do about it. Case: StartCause::NotSignedIn, _)
chat-problems-start-next-sign-in-then-send = サインインしてから、もう一度送信してください。

# The line under the start block's sentence: what to do about it. Case: StartCause::Directory, true)
chat-problems-start-next-check-the-folder-exists = フォルダが存在し、Ensemblr が読み取れることを確認してから再試行してください。

# The line under the start block's sentence: what to do about it. Case: StartCause::Directory, false)
chat-problems-start-next-check-the-folder-exists-2 = フォルダが存在し、Ensemblr が読み取れることを確認してから、メッセージを送信してください。

# The line under the start block's sentence: what to do about it. Case: StartCause::Program, true)
chat-problems-start-next-install-or-fix-it = セットアップでインストールまたは修正してから再試行してください。

# The line under the start block's sentence: what to do about it. Case: StartCause::Program, false)
chat-problems-start-next-install-or-fix-it-2 = セットアップでインストールまたは修正してから、メッセージを送信してください。

# The line under the start block's sentence: what to do about it. Case: StartCause::Unready  | StartCause::Unknown, true)
chat-problems-start-next-retry-or-check-diagnostics = 再試行するか、診断で出力内容を確認してください。

# The line under the start block's sentence: what to do about it. Case: StartCause::Unready  | StartCause::Unknown, false)
chat-problems-start-next-sending-a-message-starts = メッセージを送信すると再び起動します。出力内容は診断で確認できます。

# The line under the start block's sentence: what to do about it. Case: ResumeProblem::NotFound
chat-problems-start-next-its-saved-conversation-is = 保存された会話は失われました。この記録はここで読めます。新しいセッションは別の会話になり、あなたのメッセージが下書きに入ります。

# The line under the start block's sentence: what to do about it. Case: ResumeProblem::Refused
chat-problems-start-next-retry-or-start-a = 再試行するか、メッセージ付きで新しいセッションを開始してください。

# The line under the start block's sentence: what to do about it. Case: ResumeProblem::NotFound
chat-problems-start-next-its-saved-conversation-is-2 = 保存された会話は失われました。この記録はここで読めます。新しいセッションは別の会話になります。

# The line under the start block's sentence: what to do about it. Case: ResumeProblem::Refused
chat-problems-start-next-sending-a-message-tries = メッセージを送信して再試行するか、新しいセッションを開始してください。

# The start block's first sentence. $agent is the Harness's name.
chat-problems-start-not-signed-in = { $agent } はサインインしていません。
chat-problems-start-directory = { $agent } はこのチャットのフォルダを使えません。
chat-problems-start-program = { $agent } はこのコンピューターで実行できません。
# $status is the exit status it ended with.
chat-problems-start-exited = { $agent } は起動中にステータス { $status } で終了しました。
chat-problems-start-unknown = { $agent } は起動しませんでした。
chat-problems-resume-not-found = { $agent } にこの会話はもうありません。
chat-problems-resume-refused = { $agent } はこの会話の再開を拒否しました。

# The tail of a rate limit's countdown line while a Continue at reset is armed. $time is a clock time.
chat-problems-continues-at = { $time } に続行
# The same line when AFK armed it.
chat-problems-afk-continues-at = 離席モードで { $time } に続行
# A tooltip's addition while a Continue at reset is armed.
chat-problems-tooltip-continues = { $time } に続行
# The HTTP status line under a failure's detail. $status is the code.
# Same as English.
chat-problems-http-status = HTTP { $status }
# The start block's second sentence. $ago is how long ago, such as "4 min ago".
chat-problems-last-answered = 最終応答：{ $ago }
