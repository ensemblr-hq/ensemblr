## The activity strip above the composer: the goal, the background work and the two popovers they open.

# The background trigger when the Harness lost contact and its tasks are unknown.
chat-activity-status-unknown = Stato sconosciuto

# Why the trigger says [`STATUS_UNKNOWN`].
chat-activity-stale-tip = Ensemblr ha perso il contatto con l’harness. I dati visibili risalgono all’ultimo aggiornamento e saranno sostituiti al prossimo.

# The lost-contact banner over the popover's list.
chat-activity-stale-banner = Dati dell’ultimo aggiornamento. Ensemblr ha perso il contatto con l’harness. Queste righe saranno sostituite al prossimo aggiornamento.

# The lost-contact banner at one line; [`STALE_BANNER`] is its tooltip.
chat-activity-stale-banner-short = Dati dell’ultimo aggiornamento. Contatto con l’harness perso.

# The goal trigger's tooltip.
chat-activity-goal-tip = Mostra l’obiettivo

# The goal trigger's tooltip while the status is the last one reported.
chat-activity-goal-stale-tip = Mostra l’obiettivo. L’harness non ha potuto confermare lo stato dopo la perdita del contatto.

# The goal popover's title.
chat-activity-goal = Obiettivo
# The trigger's line while a goal is set. $objective is the goal, on one line.
chat-activity-goal-line = Obiettivo: { $objective }

# The background popover's title.
chat-activity-background = Attività in background
# The trigger's line while background work runs. $count is how many.
chat-activity-background-count = Attività in background · { $count }

# The background trigger's label when nothing runs but its popover is still open for the last output.
chat-activity-none-running = Nessuna in corso

# The goal trigger's label where no goal shows: the Harness may or may not have one, so it names no state.
chat-activity-goal-trigger = Obiettivo

# The popover when no task runs and none is on show.
chat-activity-no-tasks = Nessuna attività in background.

# The detail of a sub-agent: where its work is. A Claude Code Subagent has no chat of its own; its messages sit in this conversation under the call that launched it.
chat-activity-subagent-output = Il suo lavoro compare nella conversazione, sotto la chiamata che l’ha avviato.

# The detail of a sub-agent beside its Show in conversation button, which already says where.
chat-activity-subagent-output-shown = Il suo lavoro compare sotto la chiamata che l’ha avviato.

# Scrolls the conversation to the call that launched a sub-agent.
chat-activity-show-in-conversation = Mostra nella conversazione

# [`SHOW_IN_CONVERSATION`]'s tooltip.
chat-activity-show-in-conversation-tip = Chiudi e vai alla chiamata che ha avviato il sottoagente

# The expanded output's collapser.
chat-activity-show-fewer-lines = Mostra meno righe

# What a goal status means, for its tooltip. Case: GoalStatus::Active
chat-activity-goal-status-tip-the-harness-works-toward = L’harness lavora per raggiungere l’obiettivo.

# What a goal status means, for its tooltip. Case: GoalStatus::Paused
chat-activity-goal-status-tip-the-goal-is-paused = L’obiettivo è in pausa. Riprendilo per continuare.

# What a goal status means, for its tooltip. Case: GoalStatus::Blocked
chat-activity-goal-status-tip-the-harness-can-t = L’harness non riesce a portare avanti l’obiettivo.

# What a goal status means, for its tooltip. Case: GoalStatus::UsageLimited
chat-activity-goal-status-tip-the-goal-stopped-on = L’obiettivo si è fermato al limite di utilizzo dell’harness.

# What a goal status means, for its tooltip. Case: GoalStatus::BudgetLimited
chat-activity-goal-status-tip-the-goal-stopped-on-2 = L’obiettivo si è fermato al budget di token.

# What a goal status means, for its tooltip. Case: GoalStatus::Complete
chat-activity-goal-status-tip-the-harness-reports-the = L’harness segnala che l’obiettivo è stato raggiunto.

# What a goal status means, for its tooltip. Case: GoalStatus::Other(_)
chat-activity-goal-status-tip-the-status-the-harness = Stato segnalato dall’harness.

# The goal's labels in its popover.
chat-activity-objective = Obiettivo

# The status row's label.
chat-activity-status = Stato

# The usage row's label.
chat-activity-usage = Utilizzo

# The last reason's label.
chat-activity-last-reason = Ultimo motivo

# The goal's actions.
chat-activity-edit = Modifica

# Clear the goal.
chat-activity-clear = Cancella

# Pause the goal.
chat-activity-pause = Metti in pausa

# Resume the goal.
chat-activity-resume = Riprendi

# Open the editor with no goal set.
chat-activity-set-goal = Imposta obiettivo

# The Edit button's tooltip.
chat-activity-edit-tip = Modifica l’obiettivo

# The Clear button's tooltip.
chat-activity-clear-tip = Rimuovi l’obiettivo. L’harness smette di lavorarci.

# The Pause button's tooltip.
chat-activity-pause-tip = Metti in pausa l’obiettivo finché non lo riprendi

# The Resume button's tooltip.
chat-activity-resume-tip = Riprendi il lavoro sull’obiettivo

# Why a goal action is off: the Harness has no goal of its own.
chat-activity-no-goal-support = Qui non puoi modificare l’obiettivo di questo harness.

# Why a goal action is off: a change is on its way.
chat-activity-goal-pending = Modifica dell’obiettivo in corso.

# The goal popover with no goal.
chat-activity-no-goal = Nessun obiettivo

# The goal popover on a Harness that never reports a goal.
chat-activity-no-goal-unknown = Ensemblr non riesce a verificare se c’è un obiettivo. «Cancella obiettivo» rimuove qualsiasi obiettivo impostato per questa chat.

# The label of Clear where the goal can't be seen: it names what it clears.
chat-activity-clear-goal = Cancella obiettivo

# Clear's tooltip where the goal can't be seen: it still sends the clear.
chat-activity-clear-unknown-tip = Ensemblr non riesce a verificare se c’è un obiettivo. Il comando di cancellazione viene comunque inviato.

# The Set goal button's tooltip.
chat-activity-set-goal-tip = Assegna un obiettivo all’agente

# The editor's title over a goal that exists.
chat-activity-edit-title = Modifica obiettivo

# The Save button's tooltip.
chat-activity-save-tip = Imposta come obiettivo

# The goal editor.
chat-activity-editor-objective-placeholder = Quale obiettivo deve raggiungere l’agente?

# The budget field's label.
chat-activity-budget = Budget di token

# The budget field's placeholder.
chat-activity-budget-placeholder = Nessun limite

# The budget field's unit, after its digits.
chat-activity-tokens-unit = token

# Save the goal.
chat-activity-save = Salva obiettivo

# Back out of the editor.
chat-activity-cancel = Annulla

# The empty-objective message.
chat-activity-objective-required = Inserisci un obiettivo.

# The not-a-number message.
chat-activity-budget-invalid = Inserisci un numero intero di token o lascia vuoto.

# A task's state, as a word. Case: BackgroundStatus::Running
chat-activity-state-running = In corso

# A task's state, as a word. Case: BackgroundStatus::Paused
chat-activity-state-paused = In pausa

# A task's state, as a word. Case: BackgroundStatus::Stopping
chat-activity-state-stopping = Arresto in corso…

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Running
chat-activity-state-stale-last-seen-running = Ultimo stato: in corso

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Paused
chat-activity-state-stale-last-seen-paused = Ultimo stato: in pausa

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Stopping
chat-activity-state-stale-last-seen-stopping = Ultimo stato: arresto in corso

# No output has arrived.
chat-activity-no-output = Ancora nessun output.

# The task has no output to read.
chat-activity-no-output-kind = Questo tipo di attività non ha un output da mostrare.

# The tail is loading for the first time.
chat-activity-loading-output = Lettura dell’output…

# The Harness can't read output.
chat-activity-no-read = Questo harness non può mostrare l’output di un’attività.

# Nothing is selected.
chat-activity-select-a-task = Seleziona un’attività per vederne l’output.

# Opens a task's output tail.
chat-activity-show-output = Mostra output

# The Copy button.
chat-activity-copy = Copia

# The Copy button's tooltip.
chat-activity-copy-tip = Copia l’output visibile

# The Copy button while earlier output was discarded: it copies the retained tail only.
chat-activity-copy-tail = Copia la parte finale

# Why Copy is off.
chat-activity-copy-off = Ancora nessun output da copiare.

# Why a stop or a goal change is off: Ensemblr lost contact with the Harness.
chat-activity-stale-off = Il contatto con l’harness è stato perso. Gli invii riprenderanno quando tornerà disponibile.

# The footer's short reason while contact is lost: Stop is off.
chat-activity-stale-stop-note = Per fermarla serve il contatto con l’harness

# Why Stop is off: the task already ended.
chat-activity-task-ended = L’attività è terminata.

# The Stop button.
chat-activity-stop = Ferma

# The Stop button, while the stop is on its way.
chat-activity-stopping = Arresto in corso…

# Why Stop is off: the Harness stops no single task.
chat-activity-no-stop-support = Questo harness non può fermare una singola attività.

# Why Stop is off: the task has no stop of its own.
chat-activity-no-stop-task = L’attività termina con il suo lavoro o con la sessione e non si può fermare da sola.

# Why Stop is off: a sub-agent ends with its turn.
chat-activity-no-stop-subagent = Il sottoagente termina con il proprio turno e non si può fermare da solo.

# Why Stop is off: it already runs.
chat-activity-stop-pending = Richiesta di arresto in corso.

# The Harness declined the stop.
chat-activity-stop-refused = L’harness ha rifiutato di fermare l’attività.

# The stop's reply never came.
chat-activity-stop-unknown = Richiesta di arresto inviata. L’esito sarà visibile al prossimo aggiornamento.

# A running task's name in a counted list; the trigger joins these with a dot. $count is how many.
chat-activity-count-running = { $count } in corso
chat-activity-count-stopping = { $count } in arresto
chat-activity-count-paused = { $count } in pausa
# The background trigger's label after contact was lost. $what is what the strip last counted.
chat-activity-last-seen = Ultimo stato: { $what }
# The compact goal trigger's tooltip. $status is the goal's status, $objective its objective.
chat-activity-goal-compact-tip = Mostra l’obiettivo. { $status }: { $objective }
# The compact background trigger's label. $count is how many tasks.
chat-activity-tasks = { $count ->
    [one] { $count } attività
   *[other] { $count } attività
}
# The background trigger's tooltip when nothing runs.
chat-activity-background-tip-none = Mostra l’ultima attività in background
# The background trigger's tooltip. $count is how many tasks.
chat-activity-background-tip = { $count ->
    [one] Mostra { $count } attività in background
   *[other] Mostra le { $count } attività in background
}
# The accessible name of the Stop button of a task. $name is the task.
chat-activity-stop-name = Ferma { $name }
# A long command output's expander. $count is how many lines it adds.
chat-activity-show-more-lines = { $count ->
    [one] Mostra { $count } riga in più
   *[other] Mostra { $count } righe in più
}
# A goal's status as the Harness reports it.
chat-activity-goal-active = Attivo
chat-activity-goal-paused = In pausa
chat-activity-goal-blocked = Bloccato
chat-activity-goal-usage-limited = Limite di utilizzo
chat-activity-goal-budget-limited = Budget raggiunto
chat-activity-goal-complete = Completato
# Usage of a goal: Claude's iterations.
chat-activity-iterations = { $count ->
    [one] { $count } iterazione
   *[other] { $count } iterazioni
}
# Usage of a goal: Codex's tokens. $used is a compact count such as 1.2k.
chat-activity-tokens = { $used } token
# Usage of a goal: tokens against the budget. $used and $budget are compact counts.
chat-activity-tokens-of = { $used } di { $budget } token
# A count in thousands. $number is such as 1.2 or 10; keep the suffix short.
# Same as English.
chat-activity-compact-thousands = { $number }k
# A count in millions. $number is such as 3.4; keep the suffix short.
# Same as English.
chat-activity-compact-millions = { $number }M
# A duration of whole seconds; keep it short.
chat-activity-elapsed-seconds = { $seconds } s
# A duration of whole minutes; keep it short.
chat-activity-elapsed-minutes = { $minutes } min
# A duration of whole hours; keep it short.
chat-activity-elapsed-hours = { $hours } h
# A duration of hours and minutes; keep it short.
chat-activity-elapsed-hours-minutes = { $hours } h { $minutes } min
# A kind of background work, as a word.
chat-activity-kind-subagent = Sottoagente
# Same as English.
chat-activity-kind-shell = Shell
# Same as English.
chat-activity-kind-monitor = Monitor
chat-activity-kind-workflow = Flusso di lavoro
chat-activity-kind-mcp-task = Attività MCP
# The tool a task ran last. $tool is the tool's name.
chat-activity-last-tool = Ultimo strumento: { $tool }
# The note that a task's output tail was cut. $shown and $total are sizes such as 8 KB.
chat-activity-cut = Ultimi { $shown } di { $total }.
# The same note when the harness didn't say how much output there was.
chat-activity-cut-unknown = Solo la fine dell’output.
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
chat-activity-copy-tail-tip = Copia l’output visibile. { $kept }. L’output precedente è stato eliminato.
# A stale row's age: how long ago the task started. $elapsed is such as 4m.
chat-activity-started-ago = Avvio: { $elapsed } fa
# The Stop button's tooltip for a task. $name is the task.
chat-activity-stop-tip = Ferma «{ $name }». Il turno e le altre attività proseguono.
# A failure of a request from the strip: the Harness can't do it.
chat-activity-failure-unsupported = Questo harness non supporta l’operazione.
# A failure of a request from the strip: no Session is running.
chat-activity-failure-not-running = La sessione è ferma, quindi non puoi inviare la richiesta.
# The popover's key hints, joined with dots; keep each short.
chat-activity-key-select = ↑↓ seleziona
chat-activity-key-show-output = ↵ mostra output
chat-activity-key-stop = ⌫ ferma
chat-activity-key-close = Esc chiudi
