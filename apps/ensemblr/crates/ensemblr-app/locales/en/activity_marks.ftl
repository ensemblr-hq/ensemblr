## The tip of the marks a Session's live work leaves on its chat tab and its Agents row.

# A mark's tip line: background tasks running. $count is how many.
activity-marks-tasks = { $count ->
    [one] 1 background task running
   *[other] { $count } background tasks running
}
# A mark's tip line: the Session has a goal set.
activity-marks-goal = Goal active
# A mark's tip line: contact with the Harness was lost.
activity-marks-stale = Status unknown: contact with the Harness was lost
# The tip of the mark inside "N more". $tip is the counts' lines, one per line.
activity-marks-hidden =
    In the chats not shown:
    { $tip }
