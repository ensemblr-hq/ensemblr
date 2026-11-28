## A Session's live status: the activity strip's trigger and popover, and the composer strip's refused model change.

# The activity strip's trigger while the Harness compacts; keep it short.
chat-status-compacting = 正在壓縮上下文…

# The status popover's title while the Harness retries. Also the trigger's text when no attempt is known.
chat-status-retrying-title = 正在重試
# The status popover's title while the Harness compacts.
chat-status-compacting-title = 正在壓縮上下文
# The status popover's title while the Harness is silent. Also the trigger's text.
chat-status-unresponsive-title = 沒有回應

# A row label in the retry popover: when the next attempt happens.
chat-status-next-attempt = 下次嘗試
# A row label in the retry popover: the last error.
chat-status-last-error = 上次錯誤
# A row label in the Not responding popover: how long the Harness has been silent.
chat-status-silent-for = 沒有回應的時間

# The Stop button on the Not responding popover.
chat-status-stop = 停止
# The line under Stop. $agent is the Harness's name, or "The Harness" when unknown.
chat-status-stop-line = 只會結束這一輪，{ $agent } 會繼續執行。
# The Harness's name in a sentence when the Session's Harness isn't known.
chat-status-the-harness = 代理程式執行工具

# The composer strip's button after a refused model change.
chat-status-pick-another-model = 選擇其他模型
# The tooltip of that button.
chat-status-pick-another-model-tip = 開啟模型選擇器。

# A length of silence in the trigger. $count is whole minutes, at least 1.
chat-status-minutes = { $count } 分鐘
# The trigger while the Harness retries, with the attempt and its limit.
chat-status-retrying-of = 正在重試 { $attempt }/{ $max }
# The trigger while the Harness retries, with the attempt only.
chat-status-retrying-attempt = 正在重試第 { $attempt } 次
# The retry's countdown. $clock is m:ss.
chat-status-next-in = { $clock } 後重試
# The trigger's line: the status, a dot, then its detail. Keep it short.
# Same as English.
chat-status-with-tail = { $head } · { $tail }

# The trigger's tooltip while the Harness retries. $name is the Harness.
chat-status-tip-retrying = { $name } 正在自動重試要求。
# The trigger's tooltip while the Harness compacts. $name is the Harness.
chat-status-tip-compacting = { $name } 正在縮減上下文以便繼續。
# The trigger's tooltip while the Harness is silent. $name is the Harness.
chat-status-tip-unresponsive = { $name } 已有一段時間沒有回應。你可以重新啟動或停止這一輪。

# The popover's text while the Harness retries. $name is the Harness.
chat-status-body-retrying = 要求失敗，{ $name } 正在自動重試，不會遺失任何內容。
# The popover's text while the Harness compacts. $name is the Harness.
chat-status-body-compacting = { $name } 正在摘要對話，以便繼續這一輪。
# The popover's text while the Harness is silent. $name is the Harness.
chat-status-body-unresponsive = 這一輪仍在進行，但 { $name } 已三分鐘沒有回應，可能已卡住。Ensemblr 不會自行處理。

# The Restart button when the Harness isn't known.
chat-status-restart = 重新啟動
# The Restart button. $name is the Harness.
chat-status-restart-named = 重新啟動 { $name }
# The line under Restart: what it does.
chat-status-restart-line = 結束這一輪，工作階段會等候你的下一則訊息。
