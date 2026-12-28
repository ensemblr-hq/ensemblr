## Words for moving a Workspace to another Environment (phase 19, part C4): the dialog, the progress on a row or card, History's moved-away row, the banner of a Move that waits, and what each refusal says.

# The menu's and palette's label.
moving-move-to = Sposta su…
# The dialog's title.
moving-title = Sposta { $workspace }
# What a Move does, under the title.
moving-body = Lo spostamento include file, commit senza push e sessioni. Questa copia viene archiviata qui al termine del trasferimento.
# Above the list of Environments.
moving-move-target = Sposta su
# A greyed row's second line.
moving-unreachable = Non è raggiungibile in questo momento
# While the check runs.
moving-checking = Verifica dei dati trasferibili tra questo computer e { $machine }…
# The check itself failed.
moving-check-failed = Impossibile controllare questo spazio di lavoro.
# What stays behind.
moving-stays = I terminali aperti si chiudono. I file ignorati da Git non vengono spostati e sono eliminati da questo computer, tranne .context, che viene spostato, e quelli coperti da «File da copiare», che l'archivio conserva qui.
# The confirm button.
moving-confirm = Sposta su { $machine }
# The confirm button before a target is checked.
moving-confirm-plain = Sposta
# Over a list of what is running.
moving-busy-title = Attendi che finiscano queste operazioni:
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-turn = C’è un turno in corso in { $session }.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-queued = { $count ->
        [one] { $count } messaggio in attesa in { $session }.
       *[other] { $count } messaggi in attesa in { $session }.
    }
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-run-script = Lo script { $name } è in esecuzione.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it. Case: setup.
moving-busy-setup = Lo script di configurazione è in esecuzione.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-job = { $label } è in attesa nella coda di calcolo.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-signed-in = { $name } non ha eseguito l’accesso su { $machine }, quindi le sue sessioni non possono ancora continuare lì.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-installed = { $name } non è installato su { $machine }, quindi le sue sessioni non possono ancora continuare lì.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-no-models = { $name } non offre alcun modello utilizzabile su { $machine }. Le sue sessioni non possono ancora continuare lì.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-unsupported = { $name } non funziona su { $machine }. Le sue sessioni non possono ancora continuare lì.
# How much moves.
moving-size = Verranno spostati circa { $size }.
# The Move is over what one carries, and what is largest.
# Same as English.
moving-too-large-part = { $name } ({ $size })
# The Move is over what one carries, and what is largest.
moving-too-large = Questo spazio di lavoro occupa { $size } e supera il limite di trasferimento di { $limit }.
# The Move is over what one carries, and what is largest.
moving-too-large-parts = Questo spazio di lavoro occupa { $size } e supera il limite di trasferimento di { $limit }. Libera spazio nelle voci più grandi ({ $parts }) e riprova.
# The Project has no remote.
moving-no-remote = Il progetto non ha un repository remoto da clonare su { $machine }.
# A Move's step, on a row or card, after "Moving to {machine}".
moving-checking-step = Controllo
# Cloning the Project there.
moving-cloning-step = Clonazione del progetto
# Writing the package.
moving-packing-step = Creazione pacchetto
# Unpacking on the target.
moving-unpacking-step = Estrazione
# The commit point.
moving-finishing-step = Archiviazione locale
# The last step.
moving-committing-step = Attivazione
# Sending, with a percentage.
moving-sending-step = Invio { $percent }%
# A row's and card's progress line.
moving-moving-to = Spostamento su { $machine } · { $step }
# A sidebar row's shorter line: the step is in its tooltip.
moving-moving-short = Spostamento su { $machine }…
# The Cancel icon's tooltip.
moving-cancel-tip = Annulla lo spostamento
# History's line on the copy a Move left.
moving-moved-to = Spostato su { $machine }
# What Restore asks of a moved-away copy.
moving-restore-ask = { $workspace } ora è su { $machine }. Ripristinare anche questa copia?
# The question's confirm button.
moving-restore-anyway = Ripristina questa copia
# A Move that archived here and waits for the target.
moving-waiting = In attesa che { $machine } completi lo spostamento
# The banner's button.
moving-retry = Riprova
# History's short line for a Move that waits on its target; the machine is in its tip.
moving-waiting-short = Spostamento in attesa
# A finished arrival's toast.
moving-finished = Spostamento di { $workspace } su { $machine } completato
# A Move that came through.
moving-moved = { $workspace } è stato spostato su { $machine }
# A Move the user cancelled.
moving-cancelled = Spostamento di { $workspace } interrotto. Lo spazio di lavoro è ancora qui, invariato.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-moving = Lo spostamento di { $workspace } è già in corso.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-not-live = { $workspace } non è attivo, quindi non può essere spostato.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-same-environment = { $workspace } è già su { $machine }.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-disk-full = Per questo spostamento su { $machine } servono { $needed } liberi. Sono disponibili { $free }.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-already-here = { $workspace } è già attivo su { $machine }.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-diverged = Su { $machine }, { $branch } contiene commit assenti da questo spazio di lavoro. Lo spostamento è stato annullato.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-checked-out = Su { $machine }, { $branch } è già in checkout in { $display }. Lo spostamento è stato annullato.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-base-missing = { $machine } non ha recuperato un commit su cui si basa questo spazio di lavoro. Lo spostamento è stato annullato. Verifica che { $machine } raggiunga il repository remoto del progetto e che il commit sia ancora presente, poi riprova.
# What a refusal says, for the dialog's alert and the failure toast. Case: expired.
moving-refused-expired = Lo spostamento ha richiesto troppo tempo ed è stato annullato. Nessun dato è stato spostato.
# What a refusal says, for the dialog's alert and the failure toast. Case: hash-mismatch.
moving-refused-hash-mismatch = I file sono cambiati durante il trasferimento. Lo spostamento è stato annullato. Riprova.
# What a refusal says, for the dialog's alert and the failure toast. Case: out-of-order-unknown-committed.
moving-refused-out-of-order-unknown-committed = I due computer non concordano sullo spostamento. Nessun dato è stato spostato. Riprova.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-names-collide = { $machine } non distingue { $first } da { $second }. Lo spostamento è stato annullato. Rinomina uno dei due file, poi riprova.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-has-child-worktrees = { $workspace } ha worktree figli. Uniscili al worktree di origine o scartali, poi sposta lo spazio di lavoro.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-failed = Spostamento non riuscito ({ $reason }). Nessun dato è stato spostato.

# What a busy Workspace names when the Session has no name: used in the lines that say where a turn runs or messages wait.
moving-busy-a-session = una sessione

# What a Move's check says for a destination whose name isn't known yet, inside a sentence.
moving-the-target = quel computer
