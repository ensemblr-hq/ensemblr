## The timeline's rows, cards, notices and every failure's sentence and next step.
# A thinking block still being written.
chat-timeline-thinking = Denkt nach
# The working row, while the turn writes its answer.
chat-timeline-writing = Schreibt
# The working row, while a call's input is being written.
chat-timeline-preparing = Bereitet einen Tool-Aufruf vor
# The working row, while a call of its kind runs.
chat-timeline-running-command = Führt einen Befehl aus
# See [`RUNNING_COMMAND`].
chat-timeline-reading = Liest
# See [`RUNNING_COMMAND`].
chat-timeline-editing = Bearbeitet
# See [`RUNNING_COMMAND`].
chat-timeline-searching = Sucht
# See [`RUNNING_COMMAND`].
chat-timeline-on-the-web = Durchsucht das Web
# See [`RUNNING_COMMAND`].
chat-timeline-subagent-at-work = Ein Subagent arbeitet
# The working row, when nothing says more.
chat-timeline-working = Arbeitet
# A prompt's menu item and button.
chat-timeline-branch = Ab hier verzweigen
# The right click menu's items.
chat-timeline-copy = Kopieren
chat-timeline-select-all = Alles auswählen
# Under a prompt sent into a running turn.
chat-timeline-steered = Gesendet, während der Agent arbeitete
# An open Subagent card with nothing to show yet.
chat-timeline-nothing-yet = Noch kein Ergebnis.
# An open Subagent card that was stopped before it reported.
chat-timeline-stopped-early = Gestoppt, bevor er etwas gemeldet hat.
# Questions that wait.
chat-timeline-waiting-answer = Wartet auf Ihre Antwort
# A permission request the Harness withdrew.
chat-timeline-withdrawn = Zurückgezogen
# A Question left unanswered.
chat-timeline-no-answer = Keine Antwort
# An interrupted turn, as a notice.
chat-timeline-you-stopped = Sie haben den Turn gestoppt
# The timeline, to a screen reader.
chat-timeline-timeline = Verlauf
# How the user answered a permission request. Case: ApprovalAnswer::Allow
chat-timeline-answered-allowed = Erlaubt
# How the user answered a permission request. Case: ApprovalAnswer::AllowForSession
chat-timeline-answered-allowed-for-this-session = Für diese Sitzung erlaubt
# How the user answered a permission request. Case: ApprovalAnswer::Deny
chat-timeline-answered-denied = Abgelehnt
# What a notice says. Case: SessionNotice::Compacted
chat-timeline-notice-context-compacted = Kontext verdichtet
# What a notice says. Case: SessionNotice::SteerQueued
chat-timeline-notice-your-message-waits-in = Ihre Nachricht wartet in der Warteschlange: Der Turn konnte sie nicht annehmen
# What a notice says. Case: SessionNotice::PlanSubmitted
chat-timeline-notice-plan-submitted-for-your = Plan zum Review eingereicht
# What a notice says. Case: SessionNotice::CheckpointFailed
chat-timeline-notice-this-turn-has-no = Dieser Turn hat keinen Checkpoint: Er ließ sich nicht aufzeichnen
# What a notice says. Case: SessionNotice::CheckpointRestored
chat-timeline-notice-files-restored-to-an = Dateien auf einen früheren Checkpoint zurückgesetzt
# What a notice says. Case: SessionNotice::LinkedDirectoriesApplied
chat-timeline-notice-linked-directories-updated = Verknüpfte Verzeichnisse aktualisiert
# What a command's output is headed when the Harness names no command.
chat-timeline-command-output = Befehlsausgabe
# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, _, _, true)
chat-timeline-mode-change-switched-to-plan-mode = Zum Planmodus gewechselt · AFK aus
# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, ..)
chat-timeline-mode-change-switched-to-plan-mode-2 = Zum Planmodus gewechselt
# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, true, _)
chat-timeline-mode-change-switched-to-afk-plan = Zu AFK gewechselt · Planmodus aus
# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, ..)
chat-timeline-mode-change-switched-to-afk = Zu AFK gewechselt
# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, true, _)
chat-timeline-mode-change-plan-mode-off = Planmodus aus
# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, true)
chat-timeline-mode-change-afk-off = AFK aus
# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, false)
chat-timeline-mode-change-plan-mode-and-afk = Planmodus und AFK aus
# The Session's Harness by name, once its summary came. Case: agent.map_or
chat-timeline-agent-name-the-agent = Der Agent
# The Continue at reset switch's tooltip.
chat-timeline-continue-at-reset-tip = Sendet „Fortfahren“ von selbst eine halbe Minute nach dem Zurücksetzen des Limits. Senden Sie vorher etwas, schaltet es sich aus.
# A recovery's button. Case: Recovery::Retry
chat-timeline-recovery-retry = Erneut versuchen
# A recovery's button. Case: Recovery::EditPrompt
chat-timeline-recovery-edit-prompt = Prompt bearbeiten
# A recovery's button. Case: Recovery::ChangePermissionMode
chat-timeline-recovery-change-permission-mode = Berechtigungsmodus ändern
# A recovery's button. Case: Recovery::SignIn
chat-timeline-recovery-sign-in = Anmelden
# A recovery's button. Case: Recovery::SwitchModel
chat-timeline-recovery-switch-model = Modell wechseln
# A recovery's button. Case: Recovery::NewSession
chat-timeline-recovery-new-session = Neue Sitzung
# A recovery's button. Case: Recovery::StatusPage
chat-timeline-recovery-open-status-page = Statusseite öffnen
# A recovery's button. Case: Recovery::OpenDiagnostics
chat-timeline-recovery-open-diagnostics = Diagnose öffnen
# A recovery's button. Case: Recovery::OpenSetup
chat-timeline-recovery-open-setup = Einrichtung öffnen
# A recovery's button. Case: Recovery::OpenConnectors
chat-timeline-recovery-open-connectors = Connectors öffnen
# A recovery's button. Case: Recovery::Restart
chat-timeline-recovery-restart = Neu starten
# A recovery's button. Case: Recovery::TurnOffPlanMode
chat-timeline-recovery-turn-plan-mode-off = Planmodus ausschalten
# A recovery's button. Case: Recovery::TurnOffAfk
chat-timeline-recovery-turn-afk-off = AFK ausschalten
# The Continue button's label while a Continue at reset is armed.
chat-timeline-continue-now = Jetzt fortfahren
# The empty tab's second line, before the branch it works on.
chat-timeline-works-on = Arbeitet auf Branch
# The empty tab when no Harness can take a message.
chat-timeline-no-agent = Kein Agent bereit: Installieren Sie einen und melden Sie sich an.
# Why the user is asked. Case: AskReason::ApprovalRequired
chat-timeline-why-this-workspace-asks-before = Dieser Workspace fragt, bevor ein Tool schreibt.
# Why the user is asked. Case: AskReason::OutsideWorkspace
chat-timeline-why-it-would-write-outside = Es würde außerhalb des Workspace schreiben.
# Why the user is asked. Case: AskReason::ConnectorAskFirst
chat-timeline-why-you-set-this-connector = Sie haben diesen Connector auf „Erst fragen“ gestellt.
# The approval card's buttons.
chat-timeline-allow = Erlauben
chat-timeline-allow-for-session = Für diese Sitzung erlauben
chat-timeline-deny = Ablehnen
# Under a Question that takes several options.
chat-timeline-pick-several = Wählen Sie beliebig viele
# The field under the options.
chat-timeline-something-else = Etwas anderes…
# Opens the note.
chat-timeline-add-note = Notiz hinzufügen
# The question card's buttons.
chat-timeline-decline = Ablehnen
chat-timeline-back = Zurück
# The last step's tab.
# Same as English.
chat-timeline-review = Review
# After a first Esc.
chat-timeline-esc-again = Esc erneut drücken zum Ablehnen
# The answers didn't reach the agent.
chat-timeline-not-sent = Ihre Antworten konnten nicht gesendet werden. Versuchen Sie es erneut.
# An approval's answer didn't reach the agent.
chat-timeline-approval-not-sent = Ihre Antwort konnte nicht gesendet werden. Wählen Sie erneut.
# What the button that goes on says. Case: Next::Question
chat-timeline-next-next = Weiter
# What the button that goes on says. Case: Next::Review
# Same as English.
chat-timeline-next-review = Review
# What the button that goes on says. Case: Next::SendOne
chat-timeline-next-send-answer = Antwort senden
# What the button that goes on says. Case: Next::SendAll
chat-timeline-next-send-answers = Antworten senden
# What Enter does, in a key hint. Case: Next::Question
chat-timeline-enter-hint-next = weiter
# What Enter does, in a key hint. Case: Next::Review
# Same as English.
chat-timeline-enter-hint-review = review
# What Enter does, in a key hint. Case: Next::SendOne | Next::SendAll
chat-timeline-enter-hint-send = senden
# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-it-didn-t-say = Es hat nicht gesagt, wann das Limit zurückgesetzt wird. Prüfen Sie Tarif und Abrechnung.
# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-check-the-plan-and = Prüfen Sie Tarif und Abrechnung und machen Sie dann weiter.
# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-change-the-prompt-and = Ändern Sie den Prompt und senden Sie ihn erneut.
# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-sends-the-prompt = „Erneut versuchen“ sendet den Prompt noch einmal.
# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-the-provider-says-why = Der Anbieter nennt den Grund unter „Details“. Versuchen Sie es nach der Behebung erneut.
# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-in-a-moment = Versuchen Sie es gleich noch einmal.
# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-switch-to-another-model = Wechseln Sie zu einem anderen Modell und versuchen Sie es erneut.
# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-shorten-the-prompt-or = Kürzen Sie den Prompt oder starten Sie eine neue Sitzung.
# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-picks-up-where = „Fortfahren“ macht dort weiter, wo es stoppte, oder bearbeiten Sie den Prompt.
# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-carries-on-or = „Fortfahren“ macht weiter, oder „Erneut versuchen“ sendet den Prompt noch einmal.
# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-run-pi-in-a = Starten Sie pi in einem Terminal, geben Sie /login ein und versuchen Sie es erneut.
# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-sign-in-then-retry = Melden Sie sich an und versuchen Sie es erneut.
# The working row, while an MCP server's tool runs. $server is the server's name.
chat-timeline-using = Nutzt { $server }
# Why a test run failed. $count is how many tests.
chat-timeline-tests-failed = { $count ->
    [one] { $count } Test fehlgeschlagen
   *[other] { $count } Tests fehlgeschlagen
}
# The head of a panel of Questions the user left unanswered. $total is how many.
chat-timeline-questions-left = { $total ->
    [one] Sie haben { $total } Frage unbeantwortet gelassen
   *[other] Sie haben { $total } Fragen unbeantwortet gelassen
}
# The head of a panel of Questions the user answered.
chat-timeline-questions-answered = { $total ->
    [one] Sie haben { $total } Frage beantwortet
   *[other] Sie haben { $total } Fragen beantwortet
}
# The head of a panel of Questions with some answered. $answered of $total.
chat-timeline-questions-answered-of = { $total ->
    [one] Sie haben { $answered } von { $total } Frage beantwortet
   *[other] Sie haben { $answered } von { $total } Fragen beantwortet
}
# The head of a panel of Questions the user dismissed.
chat-timeline-questions-dismissed = { $total ->
    [one] Sie haben { $total } Frage verworfen
   *[other] Sie haben { $total } Fragen verworfen
}
# The head of a panel of Questions the agent withdrew.
chat-timeline-questions-withdrawn = { $total ->
    [one] { $total } Frage zurückgezogen
   *[other] { $total } Fragen zurückgezogen
}
# A notice: compacting the conversation failed.
chat-timeline-compaction-failed = Verdichten der Unterhaltung fehlgeschlagen
# A notice: a Connector failed to start. $name is the Connector.
chat-timeline-connector-failed = Der Connector { $name } konnte nicht starten
# A notice: a Connector needs a sign-in. $name is the Connector.
chat-timeline-connector-needs-sign-in = Der Connector { $name } braucht Ihre Anmeldung
# A Harness warning's headline by where it came from.
chat-timeline-warning-hook = Ein Hook hat ein Problem gemeldet
chat-timeline-warning-extension = Eine Erweiterung hat ein Problem gemeldet
chat-timeline-warning-config = Konfigurationswarnung
chat-timeline-warning-harness = Der Agent hat gewarnt
# A Harness warning with a name. $what is the headline, $name what it names.
chat-timeline-warning-named = { $what }: { $name }
# The one notice for two or more Connectors that failed to start. $count is how many.
chat-timeline-connectors-failed = { $count } Connectors konnten nicht starten
# The one notice for two or more Connectors that need a sign-in. $count is how many.
chat-timeline-connectors-sign-in = { $count } Connectors brauchen Ihre Anmeldung
# The one notice for Connectors down for both reasons. $total are down, $sign_in need a sign-in, $failed failed to start.
chat-timeline-connectors-both = { $total } Connectors sind nicht verfügbar: { $sign_in } { $sign_in ->
    [one] braucht
   *[other] brauchen
} Ihre Anmeldung. Start fehlgeschlagen: { $failed }
# One Connector's line in the notice's Details. $name is the Connector.
chat-timeline-connector-line-sign-in = { $name } (braucht Ihre Anmeldung)
chat-timeline-connector-line-failed = { $name } (konnte nicht starten)
# A goal notice. $objective is the goal.
chat-timeline-goal-set = Ziel gesetzt: { $objective }
chat-timeline-goal-cleared = Ziel entfernt
chat-timeline-goal-reached = Ziel erreicht
chat-timeline-goal-paused = Ziel pausiert
chat-timeline-goal-resumed = Ziel fortgesetzt
# What a kind of background work is called, lowercase, inside a sentence.
chat-timeline-kind-subagent = Subagent
chat-timeline-kind-shell = Shell-Befehl
chat-timeline-kind-monitor = Monitor
chat-timeline-kind-workflow = Workflow
chat-timeline-kind-mcp-task = MCP-Aufgabe
# A kind of background work the app doesn't know. $name is what the Harness called it.
chat-timeline-kind-other = Aufgabe ({ $name })
# The line of background work that started, by kind.
chat-timeline-started-subagent = Subagent gestartet
chat-timeline-started-shell = Shell-Befehl gestartet
chat-timeline-started-monitor = Monitor gestartet
chat-timeline-started-workflow = Workflow gestartet
chat-timeline-started-mcp-task = MCP-Aufgabe gestartet
# The line of background work of an unknown kind that started. $name is what the Harness called it.
chat-timeline-started-other = Aufgabe gestartet ({ $name })
# How a background task ended, lowercase, after its kind.
chat-timeline-outcome-completed = abgeschlossen
chat-timeline-outcome-stopped = gestoppt
chat-timeline-outcome-failed = fehlgeschlagen
chat-timeline-outcome-replaced = ersetzt
# The line of background work that ended. $kind is its kind and $outcome how it ended, as words.
chat-timeline-background-ended = { $kind }: { $outcome }
# A failed turn's sentence. $agent is the Session's Harness, or "The agent" when unknown.
chat-timeline-failure-rate-limit = { $agent } hat das Ratenlimit seines Tarifs erreicht.
chat-timeline-failure-billing = Das Konto beim Anbieter kann diesen Turn nicht bezahlen.
chat-timeline-failure-refusal = Das Modell hat die Antwort abgelehnt.
# $status is the exit status of its process.
chat-timeline-failure-crash-status = { $agent } wurde gestoppt: Der Prozess endete mit Status { $status }.
chat-timeline-failure-crash-killed = { $agent } wurde gestoppt: Der Prozess wurde beendet.
chat-timeline-failure-disconnected = { $agent } hat die Verbindung zum Anbieter verloren.
chat-timeline-failure-not-signed-in = { $agent } ist nicht angemeldet.
chat-timeline-failure-other = Der Turn ist fehlgeschlagen.
chat-timeline-failure-account-blocked = Der Anbieter von { $agent } hat dieses Konto gesperrt.
chat-timeline-failure-provider-unavailable = Der Anbieter von { $agent } ist nicht verfügbar.
chat-timeline-failure-invalid-request = Der Anbieter hat die Anfrage abgelehnt.
chat-timeline-failure-model-unavailable = Das Modell steht diesem Konto nicht zur Verfügung.
chat-timeline-failure-context-full = Die Unterhaltung passt nicht mehr in das Kontextfenster des Modells.
# The sentence for a turn that hit a limit.
chat-timeline-limit-output = Das Modell hat sein Ausgabelimit für diesen Turn erreicht.
chat-timeline-limit-turns = { $agent } hat sein Turn-Limit erreicht.
chat-timeline-limit-spend = { $agent } hat sein Ausgabenlimit für diesen Turn erreicht.
chat-timeline-limit-attempts = { $agent } hat keine Versuche mehr.
# The sentence for a turn that was cancelled.
chat-timeline-cancelled-harness = { $agent } hat den Turn abgebrochen.
chat-timeline-cancelled-hook = Ein Hook hat den Turn gestoppt.
# The second line of a rate-limit row whose reset has passed. $time is a clock time.
chat-timeline-reset-passed = Zurückgesetzt um { $time }.
# A tool call the daemon refused without asking, and why. $tool is the tool.
chat-timeline-refused-read-only = { $tool } abgelehnt: Dieser Workspace ist „Nur lesen“.
chat-timeline-refused-plan-mode = { $tool } abgelehnt: Der Planmodus war an und liest nur.
chat-timeline-refused-unvouched = { $tool } abgelehnt: Ensemblr kann für dieses Tool nicht bürgen.
chat-timeline-refused-afk = { $tool } abgelehnt: AFK war an, daher konnte nichts auf Sie warten.
chat-timeline-refused-afk-history = { $tool } abgelehnt: AFK war an und dies merged oder schreibt den Verlauf um.
chat-timeline-refused-compute-queue = { $tool } abgelehnt: Rechenintensive Befehle laufen über die Rechenwarteschlange.
chat-timeline-refused-harness-launch = { $tool } abgelehnt: Agenten starten andere Agenten als Ensemblr-Sitzungen.
chat-timeline-refused-linked-directory = { $tool } abgelehnt: Verknüpfte Ordner sind schreibgeschützt.
chat-timeline-refused-other-worktree = { $tool } abgelehnt: Der Agent eines Unter-Worktrees schreibt nur in seinem eigenen Worktree.
chat-timeline-refused-not-planning = { $tool } abgelehnt: Der Planmodus ist aus.
chat-timeline-refused-plan-enter = { $tool } abgelehnt: Nur Sie schalten den Planmodus ein.
chat-timeline-refused-descendant = { $tool } abgelehnt: Nur der Hauptagent reicht Pläne ein oder fragt Sie.
chat-timeline-refused-unreachable = { $tool } abgelehnt: Ensemblr konnte es nicht prüfen.
chat-timeline-refused-connector-off = { $tool } abgelehnt: Sie haben den Connector dafür in dieser Sitzung ausgeschaltet.
chat-timeline-refused-unanswered = { $tool } abgelehnt: Niemand hat rechtzeitig geantwortet.
# The rule that refused a tool, as the Details of its row name it.
chat-timeline-rule-read-only = Berechtigungsmodus: Nur lesen
chat-timeline-rule-plan-mode = Planmodus war für diese Sitzung an
chat-timeline-rule-unvouched = Tool, für das Ensemblr nicht bürgt
chat-timeline-rule-afk = AFK war für diese Sitzung an
chat-timeline-rule-afk-history = AFK lehnt Merges und Verlaufsumschreibungen ab
chat-timeline-rule-compute-queue = Rechenintensive Befehle laufen über die Rechenwarteschlange
chat-timeline-rule-harness-launch = Agenten starten andere Agenten als Ensemblr-Sitzungen
chat-timeline-rule-linked-directory = Verknüpfte Ordner sind schreibgeschützt
chat-timeline-rule-other-worktree = Der Agent eines Unter-Worktrees schreibt nur in seinem eigenen Worktree
chat-timeline-rule-not-planning = Planmodus ist aus: Pläne lassen sich nicht einreichen
chat-timeline-rule-plan-enter = Nur der Benutzer schaltet den Planmodus ein
chat-timeline-rule-descendant = Nur der Hauptagent reicht Pläne ein oder fragt den Benutzer
chat-timeline-rule-unreachable = Der Daemon konnte den Aufruf nicht prüfen
chat-timeline-rule-connector-off = Der Connector des Tools ist für diese Sitzung aus
chat-timeline-rule-unanswered = Die Genehmigung ist abgelaufen
# The Details line naming that rule. $rule is one of the lines above.
chat-timeline-rule = Regel: { $rule }
# The empty tab's first line. $agent is the Harness.
chat-timeline-new-chat = Neuer Chat mit { $agent }
# The approval card's title. $agent is the Harness, or "The agent". $tool is the tool.
chat-timeline-wants-to-use = { $agent } möchte { $tool } verwenden
# Which of the waiting requests or Questions shows, such as "1 of 3"; keep it short.
chat-timeline-position = { $index } von { $of }
# The question card's title with one Question. $agent is the Harness, or "The agent".
chat-timeline-has-a-question = { $agent } hat eine Frage
# The note field's placeholder. $agent is the Harness.
chat-timeline-note-for = Eine Notiz für { $agent }…
# The note field's placeholder when no Harness is known.
chat-timeline-note-for-agent = Eine Notiz für den Agenten…
# A Question's step whose header is too long for a tab; keep it short. $number counts from 1.
chat-timeline-step-title = Frage { $number }
# The review's progress when every question is answered.
chat-timeline-all-answered = Alle beantwortet
# The review's progress, such as "2 of 3 answered".
chat-timeline-answered-count = { $answered } von { $of } beantwortet
# The key hint under a Question: the keys that choose, such as "↑↓ 1-4". $max is the highest number key.
chat-timeline-choose-keys = ↑↓ 1-{ $max }
# The key hint under a Question that takes several options: what the keys do.
chat-timeline-choose-toggle = umschalten
# The key hint under a Question that takes one option: what the keys do.
chat-timeline-choose-choose = wählen
# A search call's target. $pattern is what it searched for, $path where.
# Same as English.
chat-timeline-grep-in = { $pattern } in { $path }
# The last line of a long tool input cut short. $count is how many lines are left out.
chat-timeline-input-more-lines = { $count ->
    [one]… { $count } weitere Zeile
   *[other]… { $count } weitere Zeilen
}
# A call row's sentence when it failed without saying why. $verb is the call's verb, such as Read.
chat-timeline-verb-failed = { $verb } fehlgeschlagen
# A background task row's tooltip. $id is the task's id.
chat-timeline-task-tip = Aufgabe { $id }
# Why a worktree merge was refused, as a clause inside the sentence about the merge.
chat-timeline-worktree-why-conflicts = er kollidiert mit dem Haupt-Worktree
chat-timeline-worktree-why-child-dirty = er hat nicht committete Änderungen
chat-timeline-worktree-why-root-dirty = der Haupt-Worktree hat nicht committete Änderungen
chat-timeline-worktree-why-child-busy = eine Sitzung darin arbeitet noch
chat-timeline-worktree-why-nothing-to-merge = es gibt nichts zu mergen
chat-timeline-worktree-why-git-too-old = dieses Git ist zu alt
chat-timeline-worktree-why-not-live = er ist nicht mehr aktiv
chat-timeline-worktree-why-failed = er ist fehlgeschlagen
chat-timeline-tool-read = Lesen: { $target }
chat-timeline-tool-write = Schreiben: { $target }
chat-timeline-tool-edit = Bearbeiten: { $target }
chat-timeline-tool-patch = Patch: { $target }
chat-timeline-tool-bash = Bash: { $target }
chat-timeline-tool-grep = Textsuche: { $target }
chat-timeline-tool-glob = Dateisuche: { $target }
chat-timeline-tool-list = Ordnerinhalt: { $target }
chat-timeline-tool-fetch = Abruf: { $target }
chat-timeline-tool-search = Websuche: { $target }
chat-timeline-tool-subagent = Subagent: { $target }
chat-timeline-tool-tasks = Aufgabenliste

# A file's right click menu: a tool line's, or an opened picture's.
chat-timeline-open-in-tab = Im Tab öffnen
chat-timeline-open-diff-in-tab = Diff im Tab öffnen
chat-timeline-open-in-image-viewer = Im Bildbetrachter öffnen
chat-timeline-show-in-folder = Im Ordner anzeigen
