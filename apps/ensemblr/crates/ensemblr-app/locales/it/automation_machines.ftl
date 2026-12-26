## Every word about the one Machine that runs a Fleet's automations (ADR 0276): Repository → Scripts, Settings → Environments, the dialogs and the notices.

# The section of Repository → Scripts.
automation-machines-title = Dove vengono eseguite le automazioni

# Opens the Fleet section of Settings.
automation-machines-change = Cambia

# Opens the Fleet section while no Machine is chosen.
automation-machines-choose = Scegli una macchina

# Over the rows. $machine is the selected Machine.
automation-machines-line-runs = Le automazioni vengono eseguite su { $machine }, per tutti i repository.

# Over the rows while the selected Machine waits. $machine is that one, $stopping the names it waits for, $count how many.
automation-machines-line-moving = { $count ->
    [one] Le automazioni passeranno a { $machine } quando { $stopping } si sarà fermata. Il lavoro già avviato lì viene portato a termine.
   *[other] Le automazioni passeranno a { $machine } quando { $stopping } si saranno fermate. Il lavoro già avviato lì viene portato a termine.
}

# Over the rows while nothing is chosen.
automation-machines-line-none = Nessuna macchina è scelta, quindi non viene eseguita nessuna automazione.

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = Da aggiornare

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = Non raggiungibile

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = Connessione

# A row's pill: the selected Machine lacks the repository.
automation-machines-state-no-repository = Senza repository

# A row's pill: the Machine finishes its work before another takes over.
automation-machines-state-stopping = In arresto

# A row's pill: the selected Machine waits for another to stop.
automation-machines-state-waiting = In attesa

# A row's pill: the selected Machine hasn't asked its Fleet yet.
automation-machines-state-checking = Verifica

# Under a row of another version.
automation-machines-note-older = Finché non viene aggiornata, può ancora eseguire ciò che vi è stato attivato.

# Under the selected Machine's row while it can't be reached.
automation-machines-note-nothing-runs = Non viene eseguito nulla finché non torna.

# Under an unreachable Machine that hasn't stopped. $machine is the selected one.
automation-machines-note-waits = { $machine } la sta aspettando.

# Under the selected Machine's row when it lacks the repository.
automation-machines-note-no-repository = Questo repository non c'è. Crea lì uno spazio di lavoro per clonarlo.

# Under a row that is stopping. $machine takes over.
automation-machines-note-stopping = Non avvia nulla di nuovo. { $machine } subentra quando il suo lavoro è finito.

# Under the selected Machine's row while it waits. $stopping are the names.
automation-machines-note-waiting = In attesa che si fermi { $stopping }.

# Under the selected Machine's row just after it started or woke.
automation-machines-note-checking = Prima chiede alla flotta, poi inizia.

# Under a Machine reached over SSH only.
automation-machines-outside = Fuori dalla tua flotta: esegue ciò che è attivato lì, qualunque macchina tu scelga.

# Over the pane of a Machine outside the Fleet. $machine is it, $selected the selected Machine.
automation-machines-outside-selected = { $machine } non è nella tua flotta, quindi può eseguire le stesse automazioni di { $selected }.

# The same while nothing is selected. $machine is it.
automation-machines-outside-alone = { $machine } non è nella tua flotta, quindi esegue per conto proprio ciò che attivi qui.

# A Machine lacks a tracker account. $tracker is Linear or Kaneo.
automation-machines-lacks-tracker = Lì non è stato effettuato l'accesso a { $tracker }. Collegalo in Impostazioni, Integrazioni.

# A Machine lacks a forge sign-in. $forge is GitHub or GitLab; the command follows.
automation-machines-lacks-forge = Serve l'accesso a { $forge } per prendere in carico le issue.

# The label of a Machine's limit picker.
automation-machines-limit-label = Insieme

# The limit picker's first choice.
automation-machines-limit-as-set = Come impostato

# What the first choice means.
automation-machines-limit-as-set-detail = Quello che dice ogni repository

# Under the rows.
automation-machines-limit-hint = Insieme: su quante issue di un repository lavora una macchina. Vale per tutti i suoi repository e non modifica alcun file.

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = { $machine } non è raggiungibile.
automation-machines-held-connecting = Connessione a { $machine } in corso.

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = Questo repository non è su { $machine }.

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = { $machine } va aggiornata.

# The notice shown once after the upgrade.
automation-machines-notice = Le tue automazioni si sono fermate: ora una flotta le esegue su una sola macchina.

# The notice's button.
automation-machines-notice-button = Scegli una macchina

# In "Copy settings to…".
automation-machines-copy-note = Quali automazioni sono attive e quale macchina le esegue resta invariato.

# The Fleet's card.
runs-on-title = Le automazioni vengono eseguite su

# Under it.
runs-on-body = Solo questa macchina esegue le automazioni e prende in carico le issue, per tutti i repository. Se è spenta, non viene eseguito nulla.

# The picker while nothing is chosen.
runs-on-choose = Scegli una macchina

# An alert while automations were on and nothing is chosen.
runs-on-stopped = Le tue automazioni si sono fermate. Scegli la macchina che le esegue.

# An alert while a reachable Machine hasn't stopped. $machine is it.
runs-on-waiting = In attesa che si fermi { $machine }. Il lavoro già avviato lì viene portato a termine.

# The same when it can't be reached.
runs-on-waiting-unreachable = In attesa che si fermi { $machine }. Non è raggiungibile.
runs-on-waiting-older = In attesa che si fermi { $machine }. Va aggiornata.

# Stops waiting for an unreachable Machine.
runs-on-give-up = Non tornerà

# An alert about a member on another version. $machine is it.
runs-on-older = { $machine } usa un'altra versione di Ensemblr e può ancora eseguire ciò che vi è stato attivato. La regola vale dopo l'aggiornamento.

# Opens the four limits.
runs-on-limits = Limiti di questa scelta

# A limit of the one-Machine rule.
runs-on-limit-removed = Una macchina che hai rimosso o abbandonato continua ad avviare esecuzioni finché non lo viene a sapere. Ciò che ha già avviato arriva alla fine.

# A limit of the one-Machine rule.
runs-on-limit-apart = Le macchine che non si sono mai incontrate lavorano da sole e, quando si incontrano, finiscono ciò che era in corso. Due scelte fatte su macchine che non si raggiungono possono restare entrambe attive finché non si incontrano.

# A limit of the one-Machine rule.
runs-on-limit-again = Dopo un passaggio, una issue di nuovo pronta, o una Session ripresa sulla vecchia macchina, può portare a un secondo avvio.

# A limit of the one-Machine rule.
runs-on-limit-backup = Una macchina ripristinata da un vecchio backup può credersi ancora scelta finché non raggiunge la flotta.

# The question's title. $machine is the one given up on.
give-up-title = { $machine } non tornerà?

# Its body. $selected stops waiting for $machine.
give-up-body = { $selected } smette di aspettarla. Se { $machine } è ancora accesa da qualche parte, può avviare automazioni anche lei finché non raggiunge di nuovo la flotta. Ciò che ha già avviato arriva alla fine.
give-up-body-alone = La tua flotta smette di aspettarla. Se { $machine } è ancora accesa da qualche parte, può avviare automazioni anche lei finché non raggiunge di nuovo la flotta. Ciò che ha già avviato arriva alla fine.

# Its button.
give-up-ok = Smetti di aspettarla

# Members that can't be reached now. $machines are their names.
give-up-unreachable = { $machines } ora non è raggiungibile e lo saprà più tardi. Nel frattempo non scegliere lì un'altra macchina.

# Added to the removal of the selected Machine. $machine is it.
give-up-remove-selected = Le automazioni vengono eseguite su di essa e si fermano finché non scegli un'altra macchina. Se { $machine } è ancora accesa da qualche parte, può avviarle finché non raggiunge di nuovo la flotta. Ciò che ha già avviato arriva alla fine.

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = Eseguire le automazioni su { $machine }?

# Its first sentence on a move. $machine runs them now.
choose-machine-move = Prima si ferma { $machine }. Il lavoro già avviato lì viene portato a termine.

# Its first sentence on a first choice.
choose-machine-first = Da quel momento nessun'altra macchina della flotta esegue automazioni.

# Over the list of automations.
choose-machine-turn-on = Attiva lì

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = Issue con { $marker }

# Repositories the chosen Machine doesn't have. $machine is it, $repositories their names.
choose-machine-missing = Non presenti su { $machine }: { $repositories }

# The button. $machine is the one chosen.
choose-machine-ok = Esegui su { $machine }

# The button while it works.
choose-machine-working = Attivazione…

# While the automations are read. $machine is the one chosen.
choose-machine-reading = Lettura di ciò che { $machine } può eseguire…

# The Machine declares none. $machine is it.
choose-machine-empty = Nessun repository su { $machine } dichiara ancora un'automazione.

# The automations couldn't be read. $machine is it.
choose-machine-failed = Impossibile leggere le automazioni di { $machine }.
choose-machine-selected-unread = Impossibile leggere cosa è in esecuzione ora su { $machine }.

# An automation changed while the dialog was open. $name is the automation.
choose-machine-changed = { $name } è cambiata mentre guardavi. Controllala di nuovo.
