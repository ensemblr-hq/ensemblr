## A Session's live status: the activity strip's trigger and popover, and the composer strip's refused model change.

# The activity strip's trigger while the Harness compacts; keep it short.
chat-status-compacting = 正在压缩…

# The status popover's title while the Harness retries. Also the trigger's text when no attempt is known.
chat-status-retrying-title = 正在重试
# The status popover's title while the Harness compacts.
chat-status-compacting-title = 压缩中
# The status popover's title while the Harness is silent. Also the trigger's text.
chat-status-unresponsive-title = 无响应

# A row label in the retry popover: when the next attempt happens.
chat-status-next-attempt = 下次尝试
# A row label in the retry popover: the last error.
chat-status-last-error = 上次错误
# A row label in the Not responding popover: how long the Harness has been silent.
chat-status-silent-for = 无响应时长

# The Stop button on the Not responding popover.
chat-status-stop = 停止
# The line under Stop. $agent is the Harness's name, or "The Harness" when unknown.
chat-status-stop-line = 仅结束当前轮次。{ $agent } 会继续运行。
# The Harness's name in a sentence when the Session's Harness isn't known.
chat-status-the-harness = 智能体程序

# The composer strip's button after a refused model change.
chat-status-pick-another-model = 选择其他模型
# The tooltip of that button.
chat-status-pick-another-model-tip = 打开模型选择器。

# A length of silence in the trigger. $count is whole minutes, at least 1.
chat-status-minutes = { $count } 分钟
# The trigger while the Harness retries, with the attempt and its limit.
chat-status-retrying-of = 正在第 { $attempt } 次重试，最多 { $max } 次
# The trigger while the Harness retries, with the attempt only.
chat-status-retrying-attempt = 正在第 { $attempt } 次重试
# The retry's countdown. $clock is m:ss.
chat-status-next-in = { $clock }后重试
# The trigger's line: the status, a dot, then its detail. Keep it short.
# Same as English.
chat-status-with-tail = { $head } · { $tail }

# The trigger's tooltip while the Harness retries. $name is the Harness.
chat-status-tip-retrying = { $name } 正在自动重试请求。
# The trigger's tooltip while the Harness compacts. $name is the Harness.
chat-status-tip-compacting = { $name } 正在压缩上下文，以便继续。
# The trigger's tooltip while the Harness is silent. $name is the Harness.
chat-status-tip-unresponsive = { $name } 已有一段时间没有响应。请重启它或停止本轮。

# The popover's text while the Harness retries. $name is the Harness.
chat-status-body-retrying = 请求失败，{ $name } 正在自动重试。内容不会丢失。
# The popover's text while the Harness compacts. $name is the Harness.
chat-status-body-compacting = { $name } 正在总结会话，以便继续本轮。
# The popover's text while the Harness is silent. $name is the Harness.
chat-status-body-unresponsive = 本轮运行期间，{ $name } 已有三分钟没有响应，可能已卡住。Ensemblr 不会自行处理。

# The Restart button when the Harness isn't known.
chat-status-restart = 重启
# The Restart button. $name is the Harness.
chat-status-restart-named = 重启 { $name }
# The line under Restart: what it does.
chat-status-restart-line = 结束本轮，会话将保持空闲，直到你发送下一条消息。
