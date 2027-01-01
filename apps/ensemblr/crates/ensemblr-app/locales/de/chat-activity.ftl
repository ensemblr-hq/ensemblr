## The activity strip above the composer: the goal, the background work and the two popovers they open.

# The background trigger when the Harness lost contact and its tasks are unknown.
chat-activity-status-unknown = Status unbekannt

# Why the trigger says [`STATUS_UNKNOWN`].
chat-activity-stale-tip = Ensemblr hat die Verbindung zum Harness verloren. Angezeigt wird der letzte gemeldete Stand; der nächste Bericht ersetzt ihn.

# The lost-contact banner over the popover's list.
chat-activity-stale-banner = Zuletzt gemeldet. Ensemblr hat die Verbindung zum Harness verloren; der nächste Bericht ersetzt diese Zeilen.

# The lost-contact banner at one line; [`STALE_BANNER`] is its tooltip.
chat-activity-stale-banner-short = Zuletzt gemeldet. Verbindung zum Harness verloren.

# The goal trigger's tooltip.
chat-activity-goal-tip = Ziel zeigen

# The goal trigger's tooltip while the status is the last one reported.
chat-activity-goal-stale-tip = Ziel zeigen. Der Harness hat diesen Status seit dem Verbindungsverlust nicht bestätigt.

# The goal popover's title.
chat-activity-goal = Ziel

# The background popover's title.
chat-activity-background = Hintergrundarbeit

# The background trigger's label when nothing runs but its popover is still open for the last output.
chat-activity-none-running = Nichts aktiv

# The goal trigger's label where no goal shows: the Harness may or may not have one, so it names no state.
chat-activity-goal-trigger = Ziel

# The popover when no task runs and none is on show.
chat-activity-no-tasks = Im Hintergrund läuft nichts.

# The detail of a sub-agent: where its work is. A Claude Code Subagent has no chat of its own; its messages sit in this conversation under the call that launched it.
chat-activity-subagent-output = Seine Arbeit steht in dieser Unterhaltung, unter seinem Aufruf.

# The detail of a sub-agent beside its Show in conversation button, which already says where.
chat-activity-subagent-output-shown = Seine Arbeit steht unter seinem Aufruf.

# Scrolls the conversation to the call that launched a sub-agent.
chat-activity-show-in-conversation = In Unterhaltung zeigen

# [`SHOW_IN_CONVERSATION`]'s tooltip.
chat-activity-show-in-conversation-tip = Dies schließen und die Unterhaltung zum Aufruf scrollen, der den Subagenten gestartet hat

# The expanded output's collapser.
chat-activity-show-fewer-lines = Weniger Zeilen zeigen

# What a goal status means, for its tooltip. Case: GoalStatus::Active
chat-activity-goal-status-tip-the-harness-works-toward = Der Harness arbeitet auf das Ziel hin.

# What a goal status means, for its tooltip. Case: GoalStatus::Paused
chat-activity-goal-status-tip-the-goal-is-paused = Das Ziel ist pausiert. Setzen Sie es fort, um weiterzumachen.

# What a goal status means, for its tooltip. Case: GoalStatus::Blocked
chat-activity-goal-status-tip-the-harness-can-t = Der Harness kommt beim Ziel nicht voran.

# What a goal status means, for its tooltip. Case: GoalStatus::UsageLimited
chat-activity-goal-status-tip-the-goal-stopped-on = Nutzungslimit des Harness erreicht. Die Arbeit am Ziel wurde gestoppt.

# What a goal status means, for its tooltip. Case: GoalStatus::BudgetLimited
chat-activity-goal-status-tip-the-goal-stopped-on-2 = Token-Budget erreicht. Die Arbeit am Ziel wurde gestoppt.

# What a goal status means, for its tooltip. Case: GoalStatus::Complete
chat-activity-goal-status-tip-the-harness-reports-the = Der Harness meldet das Ziel als erreicht.

# What a goal status means, for its tooltip. Case: GoalStatus::Other(_)
chat-activity-goal-status-tip-the-status-the-harness = Der vom Harness gemeldete Status.

# The goal's labels in its popover.
chat-activity-objective = Zielvorgabe

# The status row's label.
# Same as English.
chat-activity-status = Status

# The usage row's label.
chat-activity-usage = Verbrauch

# The last reason's label.
chat-activity-last-reason = Letzter Grund

# The goal's actions.
chat-activity-edit = Bearbeiten

# Clear the goal.
chat-activity-clear = Entfernen

# Pause the goal.
chat-activity-pause = Pausieren

# Resume the goal.
chat-activity-resume = Fortsetzen

# Open the editor with no goal set.
chat-activity-set-goal = Ziel setzen
# The Edit button's tooltip.
chat-activity-edit-tip = Zielvorgabe ändern
# The Clear button's tooltip.
chat-activity-clear-tip = Ziel entfernen. Der Harness arbeitet nicht mehr darauf hin.
# The Pause button's tooltip.
chat-activity-pause-tip = Ziel pausieren, bis Sie es fortsetzen
# The Resume button's tooltip.
chat-activity-resume-tip = Wieder auf das Ziel hinarbeiten
# Why a goal action is off: the Harness has no goal of its own.
chat-activity-no-goal-support = Dieser Harness hat kein Ziel, das sich von hier ändern lässt.
# Why a goal action is off: a change is on its way.
chat-activity-goal-pending = Eine Zieländerung ist unterwegs.
# The goal popover with no goal.
chat-activity-no-goal = Kein Ziel
# The goal popover on a Harness that never reports a goal.
chat-activity-no-goal-unknown = Ensemblr kann nicht erkennen, ob ein Ziel gesetzt ist. „Ziel entfernen“ löscht jedes für diesen Chat gesetzte Ziel.
# The label of Clear where the goal can't be seen: it names what it clears.
chat-activity-clear-goal = Ziel entfernen
# Clear's tooltip where the goal can't be seen: it still sends the clear.
chat-activity-clear-unknown-tip = Ensemblr kann nicht erkennen, ob ein Ziel gesetzt ist. Das Entfernen wird trotzdem gesendet.
# The Set goal button's tooltip.
chat-activity-set-goal-tip = Dem Agenten ein Ziel geben
# The editor's title over a goal that exists.
chat-activity-edit-title = Ziel bearbeiten
# The Save button's tooltip.
chat-activity-save-tip = Dies als Ziel setzen
# The goal editor.
chat-activity-editor-objective-placeholder = Worauf soll der Agent hinarbeiten?
# The budget field's label.
chat-activity-budget = Token-Budget
# The budget field's placeholder.
chat-activity-budget-placeholder = Kein Limit
# The budget field's unit, after its digits.
chat-activity-tokens-unit = Tokens
# Save the goal.
chat-activity-save = Ziel speichern
# Back out of the editor.
chat-activity-cancel = Abbrechen
# The empty-objective message.
chat-activity-objective-required = Geben Sie eine Zielvorgabe ein.
# The not-a-number message.
chat-activity-budget-invalid = Geben Sie eine ganze Zahl an Tokens ein oder lassen Sie das Feld leer.
# A task's state, as a word. Case: BackgroundStatus::Running
chat-activity-state-running = Läuft
# A task's state, as a word. Case: BackgroundStatus::Paused
chat-activity-state-paused = Pausiert
# A task's state, as a word. Case: BackgroundStatus::Stopping
chat-activity-state-stopping = Stoppt…
# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Running
chat-activity-state-stale-last-seen-running = Zuletzt: aktiv
# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Paused
chat-activity-state-stale-last-seen-paused = Zuletzt: pausiert
# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Stopping
chat-activity-state-stale-last-seen-stopping = Zuletzt: Stopp läuft
# No output has arrived.
chat-activity-no-output = Noch keine Ausgabe.
# The task has no output to read.
chat-activity-no-output-kind = Dieser Aufgabentyp liefert keine Ausgabe.
# The tail is loading for the first time.
chat-activity-loading-output = Liest die Ausgabe…
# The Harness can't read output.
chat-activity-no-read = Dieser Harness kann die Ausgabe einer Aufgabe nicht zeigen.
# Nothing is selected.
chat-activity-select-a-task = Wählen Sie eine Aufgabe, um ihre Ausgabe zu sehen.
# Opens a task's output tail.
chat-activity-show-output = Ausgabe zeigen
# The Copy button.
chat-activity-copy = Kopieren
# The Copy button's tooltip.
chat-activity-copy-tip = Angezeigte Ausgabe kopieren
# The Copy button while earlier output was discarded: it copies the retained tail only.
chat-activity-copy-tail = Ende kopieren
# Why Copy is off.
chat-activity-copy-off = Noch keine Ausgabe zum Kopieren.
# Why a stop or a goal change is off: Ensemblr lost contact with the Harness.
chat-activity-stale-off = Die Verbindung zum Harness ist abgebrochen, daher lässt sich nichts senden, bis sie wieder steht.
# The footer's short reason while contact is lost: Stop is off.
chat-activity-stale-stop-note = Stopp braucht Verbindung zum Harness
# Why Stop is off: the task already ended.
chat-activity-task-ended = Diese Aufgabe ist beendet.
# The Stop button.
chat-activity-stop = Stopp
# The Stop button, while the stop is on its way.
chat-activity-stopping = Stoppt…
# Why Stop is off: the Harness stops no single task.
chat-activity-no-stop-support = Dieser Harness kann eine einzelne Aufgabe nicht stoppen.
# Why Stop is off: the task has no stop of its own.
chat-activity-no-stop-task = Diese Aufgabe hat keinen eigenen Stopp. Sie endet mit ihrer Arbeit oder mit der Sitzung.
# Why Stop is off: a sub-agent ends with its turn.
chat-activity-no-stop-subagent = Ein Subagent hat keinen eigenen Stopp. Er endet mit seinem Turn.
# Why Stop is off: it already runs.
chat-activity-stop-pending = Der Stopp ist unterwegs.
# The Harness declined the stop.
chat-activity-stop-refused = Der Harness hat das Stoppen dieser Aufgabe abgelehnt.
# The stop's reply never came.
chat-activity-stop-unknown = Der Stopp wurde gesendet, das Ergebnis ist unbekannt. Das nächste Update klärt es.
# A running task's name in a counted list; the trigger joins these with a dot. $count is how many.
chat-activity-count-running = { $count } laufen
chat-activity-count-stopping = { $count } stoppen
chat-activity-count-paused = { $count } pausiert
# The background trigger's label after contact was lost. $what is what the strip last counted.
chat-activity-last-seen = Zuletzt gesehen: { $what }
# The compact goal trigger's tooltip. $status is the goal's status, $objective its objective.
chat-activity-goal-compact-tip = Ziel zeigen. { $status }: { $objective }
# The compact background trigger's label. $count is how many tasks.
chat-activity-tasks = { $count ->
    [one] { $count } Aufgabe
   *[other] { $count } Aufgaben
}
# The background trigger's tooltip when nothing runs.
chat-activity-background-tip-none = Letzte Hintergrundarbeit zeigen
# The background trigger's tooltip. $count is how many tasks.
chat-activity-background-tip = { $count ->
    [one] { $count } Aufgabe im Hintergrund zeigen
   *[other] { $count } Aufgaben im Hintergrund zeigen
}
# The accessible name of the Stop button of a task. $name is the task.
chat-activity-stop-name = { $name } stoppen
# A long command output's expander. $count is how many lines it adds.
chat-activity-show-more-lines = { $count ->
    [one] { $count } weitere Zeile zeigen
   *[other] { $count } weitere Zeilen zeigen
}
# A goal's status as the Harness reports it.
chat-activity-goal-active = Aktiv
chat-activity-goal-paused = Pausiert
chat-activity-goal-blocked = Blockiert
chat-activity-goal-usage-limited = Nutzung begrenzt
chat-activity-goal-budget-limited = Budget erreicht
chat-activity-goal-complete = Abgeschlossen
# Usage of a goal: Claude's iterations.
chat-activity-iterations = { $count ->
    [one] { $count } Iteration
   *[other] { $count } Iterationen
}
# Usage of a goal: Codex's tokens. $used is a compact count such as 1.2k.
chat-activity-tokens = { $used } Tokens
# Usage of a goal: tokens against the budget. $used and $budget are compact counts.
chat-activity-tokens-of = { $used } von { $budget } Tokens
# A count in thousands. $number is such as 1.2 or 10; keep the suffix short.
chat-activity-compact-thousands = { $number } Tsd.
# A count in millions. $number is such as 3.4; keep the suffix short.
chat-activity-compact-millions = { $number } Mio.
# A duration of whole seconds; keep it short.
chat-activity-elapsed-seconds = { $seconds } s
# A duration of whole minutes; keep it short.
chat-activity-elapsed-minutes = { $minutes } min
# A duration of whole hours; keep it short.
chat-activity-elapsed-hours = { $hours } h
# A duration of hours and minutes; keep it short.
chat-activity-elapsed-hours-minutes = { $hours } h { $minutes } min
# A kind of background work, as a word.
# Same as English.
chat-activity-kind-subagent = Subagent
# Same as English.
chat-activity-kind-shell = Shell
# Same as English.
chat-activity-kind-monitor = Monitor
# Same as English.
chat-activity-kind-workflow = Workflow
chat-activity-kind-mcp-task = MCP-Aufgabe
# The tool a task ran last. $tool is the tool's name.
chat-activity-last-tool = Letztes Tool: { $tool }
# The note that a task's output tail was cut. $shown and $total are sizes such as 8 KB.
chat-activity-cut = Zeigt die letzten { $shown } von { $total }.
# The same note when the harness didn't say how much output there was.
chat-activity-cut-unknown = Zeigt nur das Ende der Ausgabe.
# A size in bytes.
# Same as English.
chat-activity-bytes = { $count } B
# A size in kilobytes. $number is such as 8 or 2.4.
# Same as English.
chat-activity-kilobytes = { $number } KB
# A size in megabytes. $number is such as 2.4.
# Same as English.
chat-activity-megabytes = { $number } MB
# The Copy button's tooltip while earlier output was discarded. $kept is the note on the cut, such as "Showing the last 8 KB of 3 MB".
chat-activity-copy-tail-tip = Angezeigte Ausgabe kopieren. { $kept }; frühere Ausgabe ist weg.
# A stale row's age: how long ago the task started. $elapsed is such as 4m.
chat-activity-started-ago = Vor { $elapsed } gestartet
# The Stop button's tooltip for a task. $name is the task.
chat-activity-stop-tip = „{ $name }“ stoppen. Der Turn und die anderen Aufgaben laufen weiter.
# A failure of a request from the strip: the Harness can't do it.
chat-activity-failure-unsupported = Das unterstützt dieser Harness nicht.
# A failure of a request from the strip: no Session is running.
chat-activity-failure-not-running = Die Sitzung läuft nicht, daher gibt es nichts anzufragen.
# The popover's key hints, joined with dots; keep each short.
chat-activity-key-select = ↑↓ wählen
chat-activity-key-show-output = ↵ Ausgabe zeigen
chat-activity-key-stop = ⌫ stoppen
chat-activity-key-close = Esc schließen

# The active goal.
chat-activity-goal-line = Ziel: { $objective }
# Number of background tasks.
chat-activity-background-count = Hintergrundarbeit · { $count }
