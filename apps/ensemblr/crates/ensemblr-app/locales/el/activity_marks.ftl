## The tip of the marks a Session's live work leaves on its chat tab and its Agents row.

# A mark's tip line: background tasks running. $count is how many.
activity-marks-tasks = { $count ->
    [one] 1 εργασία παρασκηνίου σε εξέλιξη
   *[other] { $count } εργασίες παρασκηνίου σε εξέλιξη
}
# A mark's tip line: the Session has a goal set.
activity-marks-goal = Ενεργός στόχος
# A mark's tip line: contact with the Harness was lost.
activity-marks-stale = Άγνωστη κατάσταση: χάθηκε η επικοινωνία με το Harness
# The tip of the mark inside "N more". $tip is the counts' lines, one per line.
activity-marks-hidden =
    Στις συνομιλίες που δεν εμφανίζονται:
    { $tip }
