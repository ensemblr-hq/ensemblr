## The tip of the marks a Session's live work leaves on its chat tab and its Agents row.

# A mark's tip line: background tasks running. $count is how many.
activity-marks-tasks = { $count ->
    [one] Hay 1 tarea en segundo plano
   *[other] Hay { $count } tareas en segundo plano
}
# A mark's tip line: the Session has a goal set.
activity-marks-goal = Objetivo activo
# A mark's tip line: contact with the Harness was lost.
activity-marks-stale = Estado desconocido. Se perdió el contacto con el ejecutor.
# The tip of the mark inside "N more". $tip is the counts' lines, one per line.
activity-marks-hidden =
    En los chats ocultos:
    { $tip }
