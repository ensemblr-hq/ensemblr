## A Session's live status: the activity strip's trigger and popover, and the composer strip's refused model change.

# The activity strip's trigger while the Harness compacts; keep it short.
chat-status-compacting = 圧縮中…

# The status popover's title while the Harness retries. Also the trigger's text when no attempt is known.
chat-status-retrying-title = 再試行中
# The status popover's title while the Harness compacts.
chat-status-compacting-title = 圧縮中
# The status popover's title while the Harness is silent. Also the trigger's text.
chat-status-unresponsive-title = 応答なし

# A row label in the retry popover: when the next attempt happens.
chat-status-next-attempt = 次の試行
# A row label in the retry popover: the last error.
chat-status-last-error = 直前のエラー
# A row label in the Not responding popover: how long the Harness has been silent.
chat-status-silent-for = 無応答の時間

# The Stop button on the Not responding popover.
chat-status-stop = 停止
# The line under Stop. $agent is the Harness's name, or "The Harness" when unknown.
chat-status-stop-line = ターンを終了するだけです。{ $agent } は動き続けます。
# The Harness's name in a sentence when the Session's Harness isn't known.
chat-status-the-harness = ハーネス

# The composer strip's button after a refused model change.
chat-status-pick-another-model = 別のモデルを選ぶ
# The tooltip of that button.
chat-status-pick-another-model-tip = モデルの選択メニューを開きます。

# A length of silence in the trigger. $count is whole minutes, at least 1.
chat-status-minutes = { $count } 分
# The trigger while the Harness retries, with the attempt and its limit.
chat-status-retrying-of = 再試行 { $attempt }/{ $max }
# The trigger while the Harness retries, with the attempt only.
chat-status-retrying-attempt = 再試行 { $attempt }
# The retry's countdown. $clock is m:ss.
chat-status-next-in = 次回まで { $clock }
# The trigger's line: the status, a dot, then its detail. Keep it short.
chat-status-with-tail = { $head } · { $tail }

# The trigger's tooltip while the Harness retries. $name is the Harness.
chat-status-tip-retrying = { $name } が自動でリクエストをやり直しています。
# The trigger's tooltip while the Harness compacts. $name is the Harness.
chat-status-tip-compacting = { $name } が続行のためコンテキストを短くしています。
# The trigger's tooltip while the Harness is silent. $name is the Harness.
chat-status-tip-unresponsive = { $name } がしばらく応答していません。再起動するか、ターンを停止してください。

# The popover's text while the Harness retries. $name is the Harness.
chat-status-body-retrying = リクエストが失敗したため、{ $name } が自動でやり直しています。失われたものはありません。
# The popover's text while the Harness compacts. $name is the Harness.
chat-status-body-compacting = ターンを続けられるよう、{ $name } が会話を要約しています。
# The popover's text while the Harness is silent. $name is the Harness.
chat-status-body-unresponsive = ターンの実行中に、{ $name } から 3 分間応答がありません。止まっている可能性があります。Ensemblr は自動では何もしません。

# The Restart button when the Harness isn't known.
chat-status-restart = 再起動
# The Restart button. $name is the Harness.
chat-status-restart-named = { $name } を再起動
# The line under Restart: what it does.
chat-status-restart-line = このターンを終了し、次のメッセージまでセッションを待機状態にします。
