## Phase 11's words (ADR 0115): the commands' labels and what each `agent` failure code says, the lead's; Builder A's words for the toggles, the review bar, the Plan card and the queue's panel are in `modes`, Builder C's for chips, the linked row, the checkpoint picker and the restore dialog in `files`.

# What a phase 11 command is called in every menu. Case: toggle-plan-mode.
agent-label-toggle-plan-mode = Planmodus
# What a phase 11 command is called in every menu. Case: toggle-afk-mode.
# Same as English.
agent-label-toggle-afk-mode = AFK
# What a phase 11 command is called in every menu. Case: approve-plan.
agent-label-approve-plan = Plan genehmigen
# What a phase 11 command is called in every menu. Case: refine-plan.
agent-label-refine-plan = Plan überarbeiten
# What a phase 11 command is called in every menu. Case: hand-off-plan.
agent-label-hand-off-plan = Plan übergeben…
# What a phase 11 command is called in every menu. Case: open-plan.
agent-label-open-plan = Plan öffnen
# What a phase 11 command is called in every menu. Case: restore-checkpoint.
agent-label-restore-checkpoint = Checkpoint wiederherstellen…
# What a phase 11 command is called in every menu. Case: attach-folder.
agent-label-attach-folder = Ordner anhängen…
# What a phase 11 command is called in every menu. Case: link-directory.
agent-label-link-directory = Ordner verknüpfen…
# What a phase 11 command is called in every menu. Case: show-compute-queue.
agent-label-show-compute-queue = Rechenwarteschlange zeigen
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-review-pending.
agent-failure-plan-tool-disconnected = Der Planmodus ist nicht verfügbar, weil der Harness nicht mit Ensemblrs Planwerkzeug verbunden ist. Stellen Sie die Verbindung wieder her und versuchen Sie es erneut.
agent-failure-plan-review-pending = Ein Plan wartet auf Ihr Review. Genehmigen, überarbeiten oder übergeben Sie ihn zuerst.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: not-planning.
agent-failure-not-planning = Dieser Chat ist nicht im Planmodus.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: no-pending-plan.
agent-failure-no-pending-plan = Kein Plan wartet auf Review.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-plan-too-long = Der Plan ist zu lang: höchstens { $limit } Zeichen.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-write-failed.
agent-failure-plan-write-failed = Der Plan konnte nicht gespeichert werden. Die letzte Version bleibt erhalten.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-not-found.
agent-failure-checkpoint-not-found = Dieser Checkpoint existiert nicht mehr: Er wurde entfernt oder nie angelegt.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-turns-running = { $running ->
        [one] { $running } Agent arbeitet in diesem Workspace. Warten Sie, bis er fertig ist, oder stoppen Sie ihn.
       *[other] { $running } Agenten arbeiten in diesem Workspace. Warten Sie, bis sie fertig sind, oder stoppen Sie sie.
    }
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-failed.
agent-failure-checkpoint-failed = Der Checkpoint konnte nicht gelesen oder wiederhergestellt werden.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-linked-directory-not-absolute = { $path } kann nicht verknüpft werden: Es ist kein vollständiger Pfad.
# A directory the user tried to link: nothing exists at the path.
agent-failure-linked-directory-missing = { $path } kann nicht verknüpft werden: Dort ist nichts.
# A directory the user tried to link: the path is a file.
agent-failure-linked-directory-not-directory = { $path } kann nicht verknüpft werden: Es ist kein Ordner.
# A directory the user tried to link: the path is the filesystem root.
agent-failure-linked-directory-root = { $path } kann nicht verknüpft werden: Es ist die ganze Festplatte.
# A directory the user tried to link: it is inside the Workspace the agent already reads.
agent-failure-linked-directory-inside-workspace = { $path } kann nicht verknüpft werden: Es liegt in diesem Workspace, den der Agent schon liest.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-too-many-linked-directories = Ein Chat kann höchstens { $limit } Ordner verknüpfen.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: unknown-job.
agent-failure-unknown-job = Dieser Job hat die Warteschlange schon verlassen.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-connector-locked = { $server } kann in dieser Sitzung nicht eingestellt werden.
