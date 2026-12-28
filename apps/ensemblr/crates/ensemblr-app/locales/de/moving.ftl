## Words for moving a Workspace to another Environment (phase 19, part C4): the dialog, the progress on a row or card, History's moved-away row, the banner of a Move that waits, and what each refusal says.

# The menu's and palette's label.
moving-move-to = Verschieben nach…
# The dialog's title.
moving-title = { $workspace } verschieben
# What a Move does, under the title.
moving-body = Dateien, ungepushte Commits und Sitzungen ziehen mit um. Diese Kopie wird hier archiviert, sobald sie angekommen sind.
# Above the list of Environments.
moving-move-target = Verschieben nach
# A greyed row's second line.
moving-unreachable = Gerade nicht erreichbar
# While the check runs.
moving-checking = { $machine } und dieser Computer werden gefragt, was sich verschieben lässt…
# The check itself failed.
moving-check-failed = Dieser Workspace konnte nicht geprüft werden.
# What stays behind.
moving-stays = Offene Terminals werden geschlossen. Von Git ignorierte Dateien ziehen nicht mit um und werden auf diesem Computer gelöscht, außer .context, das mit umzieht, und den Dateien, die „Dateien zum Kopieren“ erfasst; diese behält das Archiv hier.
# The confirm button.
moving-confirm = Nach { $machine } verschieben
# The confirm button before a target is checked.
moving-confirm-plain = Verschieben
# Over a list of what is running.
moving-busy-title = Warten Sie zuerst, bis diese fertig sind:
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-turn = In { $session } läuft ein Turn.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-queued = { $count ->
        [one] { $count } Nachricht wartet in { $session }.
       *[other] { $count } Nachrichten warten in { $session }.
    }
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-run-script = Das Skript { $name } läuft.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it. Case: setup.
moving-busy-setup = Das Setup-Skript läuft.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-job = { $label } wartet in der Rechenwarteschlange.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-signed-in = { $name } ist auf { $machine } nicht angemeldet, daher können seine Sitzungen dort noch nicht weiterlaufen.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-installed = { $name } ist auf { $machine } nicht installiert, daher können seine Sitzungen dort noch nicht weiterlaufen.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-no-models = { $name } hat auf { $machine } kein nutzbares Modell, daher können seine Sitzungen dort noch nicht weiterlaufen.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-unsupported = { $name } läuft auf { $machine } nicht, daher können seine Sitzungen dort noch nicht weiterlaufen.
# How much moves.
moving-size = Etwa { $size } werden verschoben.
# The Move is over what one carries, and what is largest.
# Same as English.
moving-too-large-part = { $name } ({ $size })
# The Move is over what one carries, and what is largest.
moving-too-large = Dieser Workspace ist { $size } groß, das Limit beim Verschieben liegt bei { $limit }.
# The Move is over what one carries, and what is largest.
moving-too-large-parts = Dieser Workspace ist { $size } groß, das Limit beim Verschieben liegt bei { $limit }. Am größten: { $parts }. Räumen Sie diese auf und versuchen Sie es erneut.
# The Project has no remote.
moving-no-remote = Dieses Projekt hat kein Remote und lässt sich daher auf { $machine } nicht klonen.
# A Move's step, on a row or card, after "Moving to {machine}".
moving-checking-step = Prüft
# Cloning the Project there.
moving-cloning-step = Klont das Projekt
# Writing the package.
moving-packing-step = Packt
# Unpacking on the target.
moving-unpacking-step = Entpackt
# The commit point.
moving-finishing-step = Archiviert hier
# The last step.
moving-committing-step = Geht live
# Sending, with a percentage.
moving-sending-step = Sendet { $percent } %
# A row's and card's progress line.
moving-moving-to = Wird nach { $machine } verschoben · { $step }
# A sidebar row's shorter line: the step is in its tooltip.
moving-moving-short = Wird nach { $machine } verschoben…
# The Cancel icon's tooltip.
moving-cancel-tip = Verschieben abbrechen
# History's line on the copy a Move left.
moving-moved-to = Nach { $machine } verschoben
# What Restore asks of a moved-away copy.
moving-restore-ask = { $workspace } liegt jetzt auf { $machine }. Diese Kopie trotzdem wiederherstellen?
# The question's confirm button.
moving-restore-anyway = Diese Kopie wiederherstellen
# A Move that archived here and waits for the target.
moving-waiting = Warten, bis { $machine } das Verschieben abschließt
# The banner's button.
moving-retry = Erneut versuchen
# History's short line for a Move that waits on its target; the machine is in its tip.
moving-waiting-short = Verschieben wartet
# A finished arrival's toast.
moving-finished = { $workspace } wurde nach { $machine } verschoben
# A Move that came through.
moving-moved = { $workspace } nach { $machine } verschoben
# A Move the user cancelled.
moving-cancelled = Verschieben von { $workspace } gestoppt. Der Workspace ist noch hier, wie er war.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-moving = { $workspace } wird bereits verschoben.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-not-live = { $workspace } ist nicht live und lässt sich nicht verschieben.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-same-environment = { $workspace } ist schon auf { $machine }.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-disk-full = Zum Verschieben braucht { $machine } { $needed } freien Speicherplatz. Verfügbar sind { $free }.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-already-here = { $workspace } ist auf { $machine } bereits live.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-diverged = { $branch } auf { $machine } hat Commits, die dieser Workspace nicht hat. Nichts wurde verschoben.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-checked-out = { $branch } ist auf { $machine } unter { $display } ausgecheckt. Nichts wurde verschoben.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-base-missing = { $machine } konnte einen Commit nicht abrufen, auf dem dieser Workspace aufbaut. Nichts wurde verschoben. Prüfen Sie, ob { $machine } das Remote des Projekts erreicht und der Commit dort noch liegt, und versuchen Sie es erneut.
# What a refusal says, for the dialog's alert and the failure toast. Case: expired.
moving-refused-expired = Das Verschieben dauerte zu lange und wurde aufgegeben. Nichts wurde verschoben.
# What a refusal says, for the dialog's alert and the failure toast. Case: hash-mismatch.
moving-refused-hash-mismatch = Die Dateien änderten sich unterwegs. Nichts wurde verschoben; versuchen Sie es erneut.
# What a refusal says, for the dialog's alert and the failure toast. Case: out-of-order-unknown-committed.
moving-refused-out-of-order-unknown-committed = Die beiden Computer waren sich beim Verschieben uneinig. Nichts wurde verschoben; versuchen Sie es erneut.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-names-collide = { $machine } kann { $first } und { $second } nicht auseinanderhalten. Nichts wurde verschoben. Benennen Sie eine der Dateien um und versuchen Sie es erneut.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-has-child-worktrees = { $workspace } hat Unter-Worktrees. Führen Sie sie zurück oder verwerfen Sie sie, und verschieben Sie dann den Workspace.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-failed = Das Verschieben ist fehlgeschlagen: { $reason }. Nichts wurde verschoben.

# What a busy Workspace names when the Session has no name: used in the lines that say where a turn runs or messages wait.
moving-busy-a-session = einer Sitzung

# What a Move's check says for a destination whose name isn't known yet, inside a sentence.
moving-the-target = Zielrechner
