## The timeline's rows, cards, notices and every failure's sentence and next step.

# A thinking block still being written.
chat-timeline-thinking = Ragionamento

# The working row, while the turn writes its answer.
chat-timeline-writing = Scrittura

# The working row, while a call's input is being written.
chat-timeline-preparing = Preparazione di una chiamata a uno strumento

# The working row, while a call of its kind runs.
chat-timeline-running-command = Esecuzione di un comando

# See [`RUNNING_COMMAND`].
chat-timeline-reading = Lettura

# See [`RUNNING_COMMAND`].
chat-timeline-editing = Modifica

# See [`RUNNING_COMMAND`].
chat-timeline-searching = Ricerca

# See [`RUNNING_COMMAND`].
chat-timeline-on-the-web = Ricerca sul web

# See [`RUNNING_COMMAND`].
chat-timeline-subagent-at-work = Un sottoagente è al lavoro

# The working row, when nothing says more.
chat-timeline-working = Al lavoro

# A prompt's menu item and button.
chat-timeline-branch = Crea ramo da qui

# The right click menu's items.
chat-timeline-copy = Copia

chat-timeline-select-all = Seleziona tutto

# Under a prompt sent into a running turn.
chat-timeline-steered = Inviato mentre l’agente lavorava

# An open Subagent card with nothing to show yet.
chat-timeline-nothing-yet = Ancora nessun risultato.

# An open Subagent card that was stopped before it reported.
chat-timeline-stopped-early = Si è fermato prima di fornire risultati.

# Questions that wait.
chat-timeline-waiting-answer = In attesa della tua risposta

# A permission request the Harness withdrew.
chat-timeline-withdrawn = Ritirata

# A Question left unanswered.
chat-timeline-no-answer = Nessuna risposta

# An interrupted turn, as a notice.
chat-timeline-you-stopped = Hai fermato il turno

# The timeline, to a screen reader.
chat-timeline-timeline = Cronologia

# How the user answered a permission request. Case: ApprovalAnswer::Allow
chat-timeline-answered-allowed = Consentito

# How the user answered a permission request. Case: ApprovalAnswer::AllowForSession
chat-timeline-answered-allowed-for-this-session = Consentito per questa sessione

# How the user answered a permission request. Case: ApprovalAnswer::Deny
chat-timeline-answered-denied = Negato

# What a notice says. Case: SessionNotice::Compacted
chat-timeline-notice-context-compacted = Contesto compattato

# What a notice says. Case: SessionNotice::SteerQueued
chat-timeline-notice-your-message-waits-in = Il messaggio resta in coda perché il turno non ha potuto riceverlo

# What a notice says. Case: SessionNotice::PlanSubmitted
chat-timeline-notice-plan-submitted-for-your = Piano inviato per la tua revisione

# What a notice says. Case: SessionNotice::CheckpointFailed
chat-timeline-notice-this-turn-has-no = Impossibile salvare il punto di ripristino per questo turno

# What a notice says. Case: SessionNotice::CheckpointRestored
chat-timeline-notice-files-restored-to-an = File riportati a un punto di ripristino precedente

# What a notice says. Case: SessionNotice::LinkedDirectoriesApplied
chat-timeline-notice-linked-directories-updated = Directory collegate aggiornate

# What a command's output is headed when the Harness names no command.
chat-timeline-command-output = Output del comando

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, _, _, true)
chat-timeline-mode-change-switched-to-plan-mode = Modalità piano attivata · AFK disattivata

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, ..)
chat-timeline-mode-change-switched-to-plan-mode-2 = Modalità piano attivata

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, true, _)
chat-timeline-mode-change-switched-to-afk-plan = AFK attivata · modalità piano disattivata

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, ..)
chat-timeline-mode-change-switched-to-afk = AFK attivata

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, true, _)
chat-timeline-mode-change-plan-mode-off = Modalità piano disattivata

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, true)
chat-timeline-mode-change-afk-off = AFK disattivata

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, false)
chat-timeline-mode-change-plan-mode-and-afk = Modalità piano e AFK disattivate

# The Session's Harness by name, once its summary came. Case: agent.map_or
chat-timeline-agent-name-the-agent = L’agente

# The Continue at reset switch's tooltip.
chat-timeline-continue-at-reset-tip = Invia «Continua» automaticamente 30 secondi dopo il ripristino del limite. Se invii prima un messaggio, l’invio automatico si disattiva.

# A recovery's button. Case: Recovery::Retry
chat-timeline-recovery-retry = Riprova

# A recovery's button. Case: Recovery::EditPrompt
chat-timeline-recovery-edit-prompt = Modifica prompt

# A recovery's button. Case: Recovery::ChangePermissionMode
chat-timeline-recovery-change-permission-mode = Cambia modalità di autorizzazione

# A recovery's button. Case: Recovery::SignIn
chat-timeline-recovery-sign-in = Accedi

# A recovery's button. Case: Recovery::SwitchModel
chat-timeline-recovery-switch-model = Cambia modello

# A recovery's button. Case: Recovery::NewSession
chat-timeline-recovery-new-session = Nuova sessione

# A recovery's button. Case: Recovery::StatusPage
chat-timeline-recovery-open-status-page = Apri la pagina di stato

# A recovery's button. Case: Recovery::OpenDiagnostics
chat-timeline-recovery-open-diagnostics = Apri Diagnostica

# A recovery's button. Case: Recovery::OpenSetup
chat-timeline-recovery-open-setup = Apri Configurazione

# A recovery's button. Case: Recovery::OpenConnectors
chat-timeline-recovery-open-connectors = Apri Connettori

# A recovery's button. Case: Recovery::Restart
chat-timeline-recovery-restart = Riavvia

# A recovery's button. Case: Recovery::TurnOffPlanMode
chat-timeline-recovery-turn-plan-mode-off = Disattiva modalità piano

# A recovery's button. Case: Recovery::TurnOffAfk
chat-timeline-recovery-turn-afk-off = Disattiva AFK

# The Continue button's label while a Continue at reset is armed.
chat-timeline-continue-now = Continua ora

# The empty tab's second line, before the branch it works on.
chat-timeline-works-on = Lavora sul branch

# The empty tab when no Harness can take a message.
chat-timeline-no-agent = Nessun agente pronto. Installane uno e accedi.

# Why the user is asked. Case: AskReason::ApprovalRequired
chat-timeline-why-this-workspace-asks-before = In questo spazio di lavoro gli strumenti chiedono conferma prima di scrivere.

# Why the user is asked. Case: AskReason::OutsideWorkspace
chat-timeline-why-it-would-write-outside = L’operazione scriverebbe fuori dallo spazio di lavoro.

# Why the user is asked. Case: AskReason::ConnectorAskFirst
chat-timeline-why-you-set-this-connector = Hai impostato «Chiedi prima» per questo connettore.

# The approval card's buttons.
chat-timeline-allow = Consenti

chat-timeline-allow-for-session = Consenti per questa sessione

chat-timeline-deny = Nega

# Under a Question that takes several options.
chat-timeline-pick-several = Scegli tutte le opzioni che vuoi

# The field under the options.
chat-timeline-something-else = Altro…

# Opens the note.
chat-timeline-add-note = Aggiungi una nota

# The question card's buttons.
chat-timeline-decline = Rifiuta

chat-timeline-back = Indietro

# The last step's tab.
chat-timeline-review = Rivedi

# After a first Esc.
chat-timeline-esc-again = Premi di nuovo Esc per rifiutare

# The answers didn't reach the agent.
chat-timeline-not-sent = Impossibile inviare le risposte. Riprova.

# An approval's answer didn't reach the agent.
chat-timeline-approval-not-sent = Impossibile inviare la risposta. Scegli di nuovo.

# What the button that goes on says. Case: Next::Question
chat-timeline-next-next = Avanti

# What the button that goes on says. Case: Next::Review
chat-timeline-next-review = Rivedi

# What the button that goes on says. Case: Next::SendOne
chat-timeline-next-send-answer = Invia risposta

# What the button that goes on says. Case: Next::SendAll
chat-timeline-next-send-answers = Invia risposte

# What Enter does, in a key hint. Case: Next::Question
chat-timeline-enter-hint-next = avanti

# What Enter does, in a key hint. Case: Next::Review
chat-timeline-enter-hint-review = rivedi

# What Enter does, in a key hint. Case: Next::SendOne | Next::SendAll
chat-timeline-enter-hint-send = invia

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-it-didn-t-say = L’agente non ha indicato quando si ripristina il limite. Controlla il piano e la fatturazione.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-check-the-plan-and = Controlla il piano e la fatturazione, poi continua.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-change-the-prompt-and = Modifica il prompt e invialo di nuovo.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-sends-the-prompt = «Riprova» invia di nuovo il prompt.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-the-provider-says-why = Il motivo indicato dal provider è in Dettagli. Riprova quando il problema è risolto.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-in-a-moment = Riprova tra poco.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-switch-to-another-model = Passa a un altro modello e riprova.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-shorten-the-prompt-or = Accorcia il prompt o avvia una nuova sessione.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-picks-up-where = «Continua» riprende da dove si era fermato. Puoi anche modificare il prompt.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-carries-on-or = «Continua» riprende il turno. «Riprova» invia di nuovo il prompt.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-run-pi-in-a = Esegui pi in un terminale, digita /login e riprova.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-sign-in-then-retry = Accedi e riprova.

# The working row, while an MCP server's tool runs. $server is the server's name.
chat-timeline-using = In uso: { $server }
# Why a test run failed. $count is how many tests.
chat-timeline-tests-failed = { $count ->
    [one] { $count } test non riuscito
   *[other] { $count } test non riusciti
}

# The head of a panel of Questions the user left unanswered. $total is how many.
chat-timeline-questions-left = { $total ->
    [one] Hai lasciato { $total } domanda senza risposta
   *[other] Hai lasciato { $total } domande senza risposta
}
# The head of a panel of Questions the user answered.
chat-timeline-questions-answered = { $total ->
    [one] Hai risposto a { $total } domanda
   *[other] Hai risposto a { $total } domande
}
# The head of a panel of Questions with some answered. $answered of $total.
chat-timeline-questions-answered-of = { $total ->
    [one] Hai risposto a { $answered } domanda su { $total }
   *[other] Hai risposto a { $answered } domande su { $total }
}
# The head of a panel of Questions the user dismissed.
chat-timeline-questions-dismissed = { $total ->
    [one] Hai ignorato { $total } domanda
   *[other] Hai ignorato { $total } domande
}
# The head of a panel of Questions the agent withdrew.
chat-timeline-questions-withdrawn = { $total ->
    [one] { $total } domanda ritirata
   *[other] { $total } domande ritirate
}

# A notice: compacting the conversation failed.
chat-timeline-compaction-failed = Impossibile compattare la conversazione
# A notice: a Connector failed to start. $name is the Connector.
chat-timeline-connector-failed = Il connettore { $name } non si è avviato
# A notice: a Connector needs a sign-in. $name is the Connector.
chat-timeline-connector-needs-sign-in = Il connettore { $name } richiede l’accesso
# A Harness warning's headline by where it came from.
chat-timeline-warning-hook = Un hook ha segnalato un problema
chat-timeline-warning-extension = Un’estensione ha segnalato un problema
chat-timeline-warning-config = Avviso di configurazione
chat-timeline-warning-harness = Avviso dell’agente
# A Harness warning with a name. $what is the headline, $name what it names.
# Same as English.
chat-timeline-warning-named = { $what }: { $name }

# The one notice for two or more Connectors that failed to start. $count is how many.
chat-timeline-connectors-failed = { $count } connettori non si sono avviati
# The one notice for two or more Connectors that need a sign-in. $count is how many.
chat-timeline-connectors-sign-in = { $count } connettori richiedono l’accesso
# The one notice for Connectors down for both reasons. $total are down, $sign_in need a sign-in, $failed failed to start.
chat-timeline-connectors-both = { $total } connettori non disponibili: { $sign_in } { $sign_in ->
    [one] richiede
   *[other] richiedono
} l’accesso, { $failed } { $failed ->
    [one] non si è avviato
   *[other] non si sono avviati
}
# One Connector's line in the notice's Details. $name is the Connector.
chat-timeline-connector-line-sign-in = { $name } (accesso richiesto)
chat-timeline-connector-line-failed = { $name } (avvio non riuscito)

# A goal notice. $objective is the goal.
chat-timeline-goal-set = Obiettivo impostato: { $objective }
chat-timeline-goal-cleared = Obiettivo cancellato
chat-timeline-goal-reached = Obiettivo raggiunto
chat-timeline-goal-paused = Obiettivo in pausa
chat-timeline-goal-resumed = Obiettivo ripreso

# What a kind of background work is called, lowercase, inside a sentence.
chat-timeline-kind-subagent = Sottoagente
chat-timeline-kind-shell = Comando shell
chat-timeline-kind-monitor = Monitor
chat-timeline-kind-workflow = Flusso di lavoro
chat-timeline-kind-mcp-task = Attività MCP
# A kind of background work the app doesn't know. $name is what the Harness called it.
chat-timeline-kind-other = Attività ({ $name })
# The line of background work that started, by kind.
chat-timeline-started-subagent = Sottoagente avviato
chat-timeline-started-shell = Comando shell avviato
chat-timeline-started-monitor = Monitor avviato
chat-timeline-started-workflow = Flusso di lavoro avviato
chat-timeline-started-mcp-task = Attività MCP avviata
# The line of background work of an unknown kind that started. $name is what the Harness called it.
chat-timeline-started-other = Attività avviata ({ $name })
# How a background task ended, lowercase, after its kind.
chat-timeline-outcome-completed = completamento
chat-timeline-outcome-stopped = arresto
chat-timeline-outcome-failed = errore
chat-timeline-outcome-replaced = sostituzione
# The line of background work that ended. $kind is its kind and $outcome how it ended, as words.
chat-timeline-background-ended = { $kind }: { $outcome }

# A failed turn's sentence. $agent is the Session's Harness, or "The agent" when unknown.
chat-timeline-failure-rate-limit = { $agent } ha raggiunto il limite di richieste del suo piano.
chat-timeline-failure-billing = L’account del provider non può pagare questo turno.
chat-timeline-failure-refusal = Il modello ha rifiutato di rispondere.
# $status is the exit status of its process.
chat-timeline-failure-crash-status = { $agent } si è fermato. Il processo si è chiuso con codice { $status }.
chat-timeline-failure-crash-killed = { $agent } si è fermato. Il processo è stato terminato.
chat-timeline-failure-disconnected = { $agent } ha perso la connessione al provider.
chat-timeline-failure-not-signed-in = { $agent } non ha effettuato l’accesso.
chat-timeline-failure-other = Il turno non è riuscito.
chat-timeline-failure-account-blocked = Il provider di { $agent } ha bloccato questo account.
chat-timeline-failure-provider-unavailable = Il provider di { $agent } non è disponibile.
chat-timeline-failure-invalid-request = Il provider ha rifiutato la richiesta.
chat-timeline-failure-model-unavailable = Il modello non è disponibile per questo account.
chat-timeline-failure-context-full = La conversazione supera la finestra di contesto del modello.
# The sentence for a turn that hit a limit.
chat-timeline-limit-output = Il modello ha raggiunto il limite di output per questo turno.
chat-timeline-limit-turns = { $agent } ha raggiunto il limite di turni.
chat-timeline-limit-spend = { $agent } ha raggiunto il limite di spesa per questo turno.
chat-timeline-limit-attempts = { $agent } ha esaurito i tentativi.
# The sentence for a turn that was cancelled.
chat-timeline-cancelled-harness = { $agent } ha annullato il turno.
chat-timeline-cancelled-hook = Un hook ha fermato il turno.
# The second line of a rate-limit row whose reset has passed. $time is a clock time.
chat-timeline-reset-passed = Il limite si è ripristinato alle { $time }.

# A tool call the daemon refused without asking, and why. $tool is the tool.
chat-timeline-refused-read-only = Chiamata a { $tool } negata. Lo spazio di lavoro è in sola lettura.
chat-timeline-refused-plan-mode = Chiamata a { $tool } negata. La modalità piano consente solo la lettura.
chat-timeline-refused-unvouched = Chiamata a { $tool } negata. Ensemblr non può garantire l’affidabilità dello strumento.
chat-timeline-refused-afk = Chiamata a { $tool } negata. Con AFK attiva, l’operazione non può aspettare la tua conferma.
chat-timeline-refused-afk-history = Chiamata a { $tool } negata. AFK è attiva e l’operazione esegue un merge o riscrive la cronologia.
chat-timeline-refused-compute-queue = Chiamata a { $tool } negata. I comandi pesanti passano dalla coda di calcolo.
chat-timeline-refused-harness-launch = Chiamata a { $tool } negata. Gli agenti avviano altri agenti come sessioni di Ensemblr.
chat-timeline-refused-linked-directory = Chiamata a { $tool } negata. Le directory collegate sono in sola lettura.
chat-timeline-refused-other-worktree = Chiamata a { $tool } negata. L’agente di un worktree figlio scrive solo nel proprio worktree.
chat-timeline-refused-not-planning = Chiamata a { $tool } negata. La modalità piano è disattivata.
chat-timeline-refused-plan-enter = Chiamata a { $tool } negata. Solo tu puoi attivare la modalità piano.
chat-timeline-refused-descendant = Chiamata a { $tool } negata. Solo l’agente principale può inviare piani o farti domande.
chat-timeline-refused-unreachable = Chiamata a { $tool } negata. Ensemblr non ha potuto verificarla.
chat-timeline-refused-connector-off = Chiamata a { $tool } negata. Hai disattivato il suo connettore per questa sessione.
chat-timeline-refused-unanswered = Chiamata a { $tool } negata. Nessuno ha risposto in tempo.

# The rule that refused a tool, as the Details of its row name it.
chat-timeline-rule-read-only = Modalità di autorizzazione: sola lettura
chat-timeline-rule-plan-mode = La modalità piano era attiva per questa sessione
chat-timeline-rule-unvouched = Ensemblr non garantisce l’affidabilità dello strumento
chat-timeline-rule-afk = AFK era attiva per questa sessione
chat-timeline-rule-afk-history = AFK rifiuta merge e riscritture della cronologia
chat-timeline-rule-compute-queue = I comandi pesanti passano dalla coda di calcolo
chat-timeline-rule-harness-launch = Gli agenti avviano altri agenti come sessioni di Ensemblr
chat-timeline-rule-linked-directory = Le directory collegate sono in sola lettura
chat-timeline-rule-other-worktree = L’agente di un worktree figlio scrive solo nel proprio worktree
chat-timeline-rule-not-planning = La modalità piano è disattivata. Non è possibile inviare piani
chat-timeline-rule-plan-enter = Solo l’utente può attivare la modalità piano
chat-timeline-rule-descendant = Solo l’agente principale può inviare piani o fare domande
chat-timeline-rule-unreachable = Il demone non ha potuto verificare la chiamata
chat-timeline-rule-connector-off = Il connettore dello strumento è disattivato per questa sessione
chat-timeline-rule-unanswered = Tempo per l’approvazione scaduto
# The Details line naming that rule. $rule is one of the lines above.
chat-timeline-rule = Regola: { $rule }

# The empty tab's first line. $agent is the Harness.
chat-timeline-new-chat = Nuova chat con { $agent }
# The approval card's title. $agent is the Harness, or "The agent". $tool is the tool.
chat-timeline-wants-to-use = { $agent } vuole usare { $tool }
# Which of the waiting requests or Questions shows, such as "1 of 3"; keep it short.
chat-timeline-position = { $index } di { $of }
# The question card's title with one Question. $agent is the Harness, or "The agent".
chat-timeline-has-a-question = { $agent } ha una domanda
# The note field's placeholder. $agent is the Harness.
chat-timeline-note-for = Una nota per { $agent }…
# The note field's placeholder when no Harness is known.
chat-timeline-note-for-agent = Una nota per l’agente…
# A Question's step whose header is too long for a tab; keep it short. $number counts from 1.
chat-timeline-step-title = Domanda { $number }
# The review's progress when every question is answered.
chat-timeline-all-answered = Tutte le risposte inviate
# The review's progress, such as "2 of 3 answered".
chat-timeline-answered-count = Risposte: { $answered } di { $of }
# The key hint under a Question: the keys that choose, such as "↑↓ 1-4". $max is the highest number key.
# Same as English.
chat-timeline-choose-keys = ↑↓ 1-{ $max }
# The key hint under a Question that takes several options: what the keys do.
chat-timeline-choose-toggle = attiva o disattiva
# The key hint under a Question that takes one option: what the keys do.
chat-timeline-choose-choose = scegli

# A search call's target. $pattern is what it searched for, $path where.
chat-timeline-grep-in = «{ $pattern }» in { $path }
# The last line of a long tool input cut short. $count is how many lines are left out.
chat-timeline-input-more-lines = { $count ->
    [one] … { $count } riga in più
   *[other] … { $count } righe in più
}
# A call row's sentence when it failed without saying why. $verb is the call's verb, such as Read.
chat-timeline-verb-failed = Errore: { $verb }
# A background task row's tooltip. $id is the task's id.
chat-timeline-task-tip = Attività { $id }
# Why a worktree merge was refused, as a clause inside the sentence about the merge.
chat-timeline-worktree-why-conflicts = è in conflitto con il worktree principale
chat-timeline-worktree-why-child-dirty = contiene modifiche senza commit
chat-timeline-worktree-why-root-dirty = il worktree principale contiene modifiche senza commit
chat-timeline-worktree-why-child-busy = una sessione è ancora al lavoro
chat-timeline-worktree-why-nothing-to-merge = non c’è nulla da unire
chat-timeline-worktree-why-git-too-old = la versione di Git è troppo vecchia
chat-timeline-worktree-why-not-live = non è più attivo
chat-timeline-worktree-why-failed = l’operazione non è riuscita
chat-timeline-tool-read = Lettura di { $target }
chat-timeline-tool-write = Scrittura in { $target }
chat-timeline-tool-edit = Modifica di { $target }
chat-timeline-tool-patch = Patch su { $target }
chat-timeline-tool-bash = Bash: { $target }
chat-timeline-tool-grep = Ricerca di { $target }
chat-timeline-tool-glob = Ricerca file: { $target }
chat-timeline-tool-list = Elenco di { $target }
chat-timeline-tool-fetch = Recupero di { $target }
chat-timeline-tool-search = Ricerca web: { $target }
chat-timeline-tool-subagent = Sottoagente: { $target }
chat-timeline-tool-tasks = Elenco attività

# A file's right click menu: a tool line's, or an opened picture's.
chat-timeline-open-in-tab = Apri in una scheda
chat-timeline-open-diff-in-tab = Apri il diff in una scheda
chat-timeline-open-in-image-viewer = Apri nel visualizzatore di immagini
chat-timeline-show-in-folder = Mostra nella cartella
