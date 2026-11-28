## The tip of the marks a Session's live work leaves on its chat tab and its Agents row.

# A mark's tip line: background tasks running. $count is how many.
activity-marks-tasks = { $count ->
   *[other] バックグラウンドタスクを { $count }件実行中
}
# A mark's tip line: the Session has a goal set.
activity-marks-goal = ゴールが有効
# A mark's tip line: contact with the Harness was lost.
activity-marks-stale = 状態不明：ハーネスとの接続が切れました
# The tip of the mark inside "N more". $tip is the counts' lines, one per line.
activity-marks-hidden =
    表示されていないチャット：
    { $tip }
