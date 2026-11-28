## The tip of the marks a Session's live work leaves on its chat tab and its Agents row.

# A mark's tip line: background tasks running. $count is how many.
activity-marks-tasks = { $count ->
    [one] { $count } tâche en arrière-plan en cours
   *[other] { $count } tâches en arrière-plan en cours
}
# A mark's tip line: the Session has a goal set.
activity-marks-goal = Objectif actif
# A mark's tip line: contact with the Harness was lost.
activity-marks-stale = État inconnu : le contact avec le harnais a été perdu
# The tip of the mark inside "N more". $tip is the counts' lines, one per line.
activity-marks-hidden =
    Dans les discussions non affichées :
    { $tip }
