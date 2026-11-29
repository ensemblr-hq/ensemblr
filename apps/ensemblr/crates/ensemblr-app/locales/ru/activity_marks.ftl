## The tip of the marks a Session's live work leaves on its chat tab and its Agents row.

# A mark's tip line: background tasks running. $count is how many.
activity-marks-tasks = { $count ->
    [one] { $count } фоновая задача выполняется
    [few] { $count } фоновые задачи выполняются
    [many] { $count } фоновых задач выполняются
   *[other] { $count } фоновой задачи выполняется
}
# A mark's tip line: the Session has a goal set.
activity-marks-goal = Цель задана
# A mark's tip line: contact with the Harness was lost.
activity-marks-stale = Статус неизвестен: связь с харнессом потеряна
# The tip of the mark inside "N more". $tip is the counts' lines, one per line.
activity-marks-hidden =
    В скрытых чатах:
    { $tip }
