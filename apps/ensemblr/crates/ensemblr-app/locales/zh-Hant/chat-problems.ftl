## Why a turn failed or a Session didn't start: one short phrase per failure, shared by the row, the tab tooltip and the notification, and the words of Continue at reset.

# The switch on a rate limit's row.
chat-problems-continue-at-reset = 在用量重設時繼續

# Under a prompt the daemon sent at the reset for the user's switch.
chat-problems-sent-at-reset = 已在用量重設時傳送

# Under a prompt the daemon sent at the reset for AFK.
chat-problems-sent-by-afk = 離開模式已在用量重設時傳送

# A Session that never answered, in the start block's second sentence. The line under a prompt that wasn't sent while the start block says why.
chat-problems-not-sent-yet = 尚未傳送

chat-problems-never-answered = 目前還沒有收到回覆。

# The disclosure under a failure, a notice and a start block.
chat-problems-details = 詳細資料

# The toggle of a running sign-in's output, apart from the failure's own Details.
chat-problems-sign-in-output = 登入輸出

# Retry's label, disabled, while the start it began runs.
chat-problems-starting = 正在啟動…

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::RateLimit
chat-problems-phrase-hit-a-rate-limit = 已達頻率限制

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Billing
chat-problems-phrase-stopped-on-billing = 因計費問題停止

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::NotSignedIn
chat-problems-phrase-lost-its-sign-in = 登入狀態已失效

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Refusal
chat-problems-phrase-declined = 已拒絕

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Interrupted
chat-problems-phrase-was-stopped = 已停止

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Crash
chat-problems-phrase-crashed = 異常終止

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Disconnected
chat-problems-phrase-lost-its-connection = 連線中斷

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Other
chat-problems-phrase-failed = 失敗

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::AccountBlocked
chat-problems-phrase-account-blocked = 帳號遭封鎖

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::ProviderUnavailable
chat-problems-phrase-provider-unavailable = 供應商無法使用

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::InvalidRequest
chat-problems-phrase-request-rejected = 要求遭拒

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::ModelUnavailable
chat-problems-phrase-model-unavailable = 模型無法使用

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::ContextFull
chat-problems-phrase-ran-out-of-context = 上下文空間已用盡

# What a turn that hit `limit` is, in a few words. Case: Limit::Output
chat-problems-limit-phrase-hit-its-output-limit = 已達輸出上限

# What a turn that hit `limit` is, in a few words. Case: Limit::Turns
chat-problems-limit-phrase-hit-its-turn-limit = 已達輪數上限

# What a turn that hit `limit` is, in a few words. Case: Limit::Spend
chat-problems-limit-phrase-hit-its-spend-limit = 已達支出上限

# What a turn that hit `limit` is, in a few words. Case: Limit::Attempts
chat-problems-limit-phrase-ran-out-of-attempts = 已用盡嘗試次數

# What a turn cancelled `by` someone is, in a few words. Case: CancelledBy::Harness
chat-problems-cancelled-phrase-was-cancelled = 已取消

# What a turn cancelled `by` someone is, in a few words. Case: CancelledBy::Hook
chat-problems-cancelled-phrase-stopped-by-a-hook = 由掛鉤停止

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::RateLimit
chat-problems-mark-failed-rate-limited = 失敗：已達頻率限制

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Refusal
chat-problems-mark-failed-the-model-refused = 失敗：模型拒絕

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Crash
chat-problems-mark-failed-the-agent-crashed = 失敗：代理程式異常終止

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Disconnected
chat-problems-mark-failed-lost-its-connection = 失敗：連線中斷

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Billing
chat-problems-mark-failed-billing = 失敗：計費問題

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Interrupted
chat-problems-mark-stopped = 已停止

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::NotSignedIn
chat-problems-mark-failed-not-signed-in = 失敗：尚未登入

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Other
chat-problems-mark-failed = 失敗

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::AccountBlocked
chat-problems-mark-failed-account-blocked = 失敗：帳號遭封鎖

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::ProviderUnavailable
chat-problems-mark-failed-provider-unavailable = 失敗：供應商無法使用

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::InvalidRequest
chat-problems-mark-failed-request-rejected = 失敗：要求遭拒

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::ModelUnavailable
chat-problems-mark-failed-model-unavailable = 失敗：模型無法使用

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::ContextFull
chat-problems-mark-failed-out-of-context = 失敗：上下文空間已用盡

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::LimitReached
chat-problems-mark-failed-hit-a-limit = 失敗：已達上限

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Cancelled
chat-problems-mark-failed-cancelled = 失敗：已取消

# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::NotSignedIn
chat-problems-problem-phrase-lost-its-sign-in = 登入狀態已失效

# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::Directory
chat-problems-problem-phrase-can-t-open-its = 無法開啟資料夾

# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::Program
chat-problems-problem-phrase-can-t-run-its = 無法執行代理程式

# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::Unready  | StartCause::Unknown
chat-problems-problem-phrase-didn-t-start = 啟動失敗

# What a Session whose Harness didn't start or resume is, in a few words. Case: ResumeProblem::NotFound
chat-problems-problem-phrase-lost-its-conversation = 找不到對話

# What a Session whose Harness didn't start or resume is, in a few words. Case: ResumeProblem::Refused
chat-problems-problem-phrase-couldn-t-resume = 無法繼續

# What a mark says for a Session that didn't start or resume. Case: StartCause::NotSignedIn
chat-problems-problem-mark-failed-not-signed-in = 失敗：尚未登入

# What a mark says for a Session that didn't start or resume. Case: StartCause::Directory
chat-problems-problem-mark-failed-can-t-open = 失敗：無法開啟資料夾

# What a mark says for a Session that didn't start or resume. Case: StartCause::Program
chat-problems-problem-mark-failed-can-t-run = 失敗：無法執行代理程式

# What a mark says for a Session that didn't start or resume. Case: StartCause::Unready  | StartCause::Unknown
chat-problems-problem-mark-failed-didn-t-start = 失敗：無法啟動

# What a mark says for a Session that didn't start or resume. Case: ResumeProblem::NotFound
chat-problems-problem-mark-failed-lost-its-conversation = 失敗：找不到對話

# What a mark says for a Session that didn't start or resume. Case: ResumeProblem::Refused
chat-problems-problem-mark-failed-couldn-t-resume = 失敗：無法繼續

# The line under the start block's sentence: what to do about it. Case: StartCause::NotSignedIn, _)
chat-problems-start-next-sign-in-then-send = 請登入後重新傳送。

# The line under the start block's sentence: what to do about it. Case: StartCause::Directory, true)
chat-problems-start-next-check-the-folder-exists = 請確認資料夾存在且 Ensemblr 可以讀取，再試一次。

# The line under the start block's sentence: what to do about it. Case: StartCause::Directory, false)
chat-problems-start-next-check-the-folder-exists-2 = 請確認資料夾存在且 Ensemblr 可以讀取，再傳送訊息。

# The line under the start block's sentence: what to do about it. Case: StartCause::Program, true)
chat-problems-start-next-install-or-fix-it = 請在初始設定中安裝或修正，再試一次。

# The line under the start block's sentence: what to do about it. Case: StartCause::Program, false)
chat-problems-start-next-install-or-fix-it-2 = 請在初始設定中安裝或修正，再傳送訊息。

# The line under the start block's sentence: what to do about it. Case: StartCause::Unready  | StartCause::Unknown, true)
chat-problems-start-next-retry-or-check-diagnostics = 請重試，或在診斷中查看輸出。

# The line under the start block's sentence: what to do about it. Case: StartCause::Unready  | StartCause::Unknown, false)
chat-problems-start-next-sending-a-message-starts = 傳送訊息即可重新啟動。你可以在診斷中查看輸出。

# The line under the start block's sentence: what to do about it. Case: ResumeProblem::NotFound
chat-problems-start-next-its-saved-conversation-is = 已找不到儲存的對話。你仍可在這裡閱讀聊天記錄。新的工作階段會建立另一段對話，並將你的訊息放入草稿。

# The line under the start block's sentence: what to do about it. Case: ResumeProblem::Refused
chat-problems-start-next-retry-or-start-a = 請重試，或用你的訊息開啟新的工作階段。

# The line under the start block's sentence: what to do about it. Case: ResumeProblem::NotFound
chat-problems-start-next-its-saved-conversation-is-2 = 已找不到儲存的對話。你仍可在這裡閱讀聊天記錄。新的工作階段會建立另一段對話。

# The line under the start block's sentence: what to do about it. Case: ResumeProblem::Refused
chat-problems-start-next-sending-a-message-tries = 傳送訊息即可重試。你也可以開啟新的工作階段。


# The start block's first sentence. $agent is the Harness's name.
chat-problems-start-not-signed-in = { $agent } 尚未登入。
chat-problems-start-directory = { $agent } 無法使用此聊天的資料夾。
chat-problems-start-program = { $agent } 無法在這部電腦執行。
# $status is the exit status it ended with.
chat-problems-start-exited = { $agent } 在啟動時結束，結束狀態為 { $status }。
chat-problems-start-unknown = { $agent } 未能啟動。
chat-problems-resume-not-found = { $agent } 已找不到這段對話。
chat-problems-resume-refused = { $agent } 拒絕繼續這段對話。

# The tail of a rate limit's countdown line while a Continue at reset is armed. $time is a clock time.
chat-problems-continues-at = 將於 { $time } 繼續
# The same line when AFK armed it.
chat-problems-afk-continues-at = 離開模式將於 { $time } 繼續
# A tooltip's addition while a Continue at reset is armed.
chat-problems-tooltip-continues = 將於 { $time } 繼續
# The HTTP status line under a failure's detail. $status is the code.
# Same as English.
chat-problems-http-status = HTTP { $status }
# The start block's second sentence. $ago is how long ago, such as "4 min ago".
chat-problems-last-answered = 上次回覆：{ $ago }。
