## Every word about the Machines that run a Fleet's automations (ADR 0276, 0316): the Default Machine card of You → Automations, Runs on of Repository → Automations and their dialogs.

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = Da aggiornare

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = Non raggiungibile

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = Connessione

# The limit picker's first choice.
automation-machines-limit-as-set = Limite per presa in carico

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = { $machine } non è raggiungibile.
automation-machines-held-connecting = Connessione a { $machine } in corso.

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = Questo repository non è su { $machine }.

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = { $machine } va aggiornata.

# In "Copy settings to…".
automation-machines-copy-note = Quali automazioni sono attive e quale macchina le esegue resta invariato.

# The Fleet's card.
runs-on-title = Macchina predefinita

# Under it.
runs-on-body = Esegue le automazioni di tutti i repository che non hanno una macchina propria. Se è spenta, non vengono eseguite.

# Over the repositories with a Machine of their own, under the default.
runs-on-except = Tranne

# One of them. $repository is its name, $machine the Machine that runs it.
runs-on-exception = { $repository } su { $machine }

# One of them whose own Machine left the Fleet, a button that opens its page. $repository is its name.
runs-on-exception-removed = { $repository }: scegli una macchina

# What a sentence calls the repositories without a git remote.
automation-machines-no-remote-repository = un repository senza remoto git

# While a Machine hasn't stopped work of another repository that takes the same issues. $machine is it.
runs-on-waiting-shared = In attesa che { $machine } fermi il lavoro sulle issue che questo repository condivide.

# The same when it can't be reached.
runs-on-waiting-shared-unreachable = In attesa che { $machine } fermi il lavoro sulle issue che questo repository condivide. Non è raggiungibile.

# The same when it runs another Ensemblr version.
runs-on-waiting-shared-older = In attesa che { $machine } fermi il lavoro sulle issue che questo repository condivide. Va aggiornata.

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
runs-on-give-up = Smetti di aspettare

# An alert about a member on another version. $machine is it.
runs-on-older = { $machine } usa un'altra versione di Ensemblr. Finché non viene aggiornata, può ancora eseguire ciò che vi è stato attivato.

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
give-up-title = Smettere di aspettare { $machine }?

# Its body. $selected stops waiting for it.
give-up-body = Fallo se non tornerà. { $selected } non aspetterà più che si fermi.
give-up-body-alone = Fallo se non tornerà. La tua flotta non aspetterà più che si fermi.

# After it, a paragraph of its own: what a Machine that is still on does. $machine is it.
give-up-still-on = Se { $machine } è ancora accesa da qualche parte, può avviare automazioni finché non raggiunge di nuovo la flotta. Ciò che ha già avviato arriva alla fine.

# Its button.
give-up-ok = Smetti di aspettare

# Members that can't be reached now. $machines are their names.
give-up-unreachable = { $machines } ora non è raggiungibile e lo saprà più tardi. Nel frattempo non scegliere lì un'altra macchina.

# Added to the removal of the selected Machine.
give-up-remove-selected = Le automazioni si fermano finché non scegli un'altra macchina.

# Added to the removal of a Machine that repositories chose for themselves. $repositories are their names.
give-up-remove-repositories = Le automazioni di { $repositories } si fermano finché non scegli per loro un'altra macchina.

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = Eseguire le automazioni su { $machine }?

# Its first sentence on a move. $machine runs them now.
choose-machine-move = { $count ->
        [one] { $machine } finisce il lavoro già avviato per { $repositories }. Gli altri tuoi repository restano dove sono.
       *[other] { $machine } finiscono il lavoro già avviato per { $repositories }. Gli altri tuoi repository restano dove sono.
    }

# The title for repositories with a choice of their own. $repository is their names.
choose-machine-title-repository = Eseguire { $repository } su { $machine }?

# The title when they go by the default again. $machine runs the default.
choose-machine-title-follow = Eseguire { $repository } su { $machine }, la macchina predefinita?

# The first sentence when the repository keeps its Machine and stops following the default.
choose-machine-stays = { $repository } resta su { $machine } quando la macchina predefinita cambia.

# The first sentence when a repository follows the default on the Machine it has.
choose-machine-follows = Da quel momento { $repository } segue la macchina predefinita.

# The first sentence for a repository that no Machine ran yet.
choose-machine-first-repository = Da quel momento nessun'altra macchina della flotta esegue { $repository }.

# Under the default's choice: a repository that keeps its own Machine.
choose-machine-stays-own = { $repository } resta su { $machine }, la sua macchina.

# The same for a repository whose own Machine left the Fleet.
choose-machine-stays-removed = { $repository } resta fermo finché non gli scegli un'altra macchina.

# The chosen Machine has no clone of the repository.
choose-machine-not-cloned = { $count ->
        [one] { $repository } non è su { $machine }, quindi le sue automazioni non partono finché non crei lì uno spazio di lavoro.
       *[other] { $repository } non sono su { $machine }, quindi le loro automazioni non partono finché non crei lì uno spazio di lavoro per ognuno.
    }

# The chosen Machine has the repository, which declares nothing.
choose-machine-empty-repository = { $repository } non dichiara ancora nessuna automazione su { $machine }.

# Why the choice is refused. $first and $second are repositories. $source is the kind of what they share and $name its name.
choose-machine-shared = { $source ->
        [linear-team] { $first } e { $second } prendono issue dallo stesso team Linear, { $name }. Devono essere eseguiti su una sola macchina.
        [linear-project] { $first } e { $second } prendono issue dallo stesso progetto Linear, { $name }. Devono essere eseguiti su una sola macchina.
        [kaneo] { $first } e { $second } prendono issue dallo stesso progetto Kaneo, { $name }. Devono essere eseguiti su una sola macchina.
       *[forge] { $first } e { $second } prendono entrambi issue da { $name }. Devono essere eseguiti su una sola macchina.
    }

# The other ways out. Issues is the Repository page of that name.
choose-machine-shared-fix = Scegli { $machine } anche per { $second }, o cambia i suoi collegamenti in Issue.

# The button that moves the repositories that share issues together. $count is how many they are.
choose-machine-run-together = { $count ->
        [2] Esegui entrambi su { $machine }
       *[other] Esegui tutti su { $machine }
    }

# The button that opens a repository's Issues page.
choose-machine-issues-of = Issue di { $repository }

# Its first sentence on a first choice.
choose-machine-first = Da quel momento nessun'altra macchina della flotta esegue automazioni.

# Over the list of automations.
choose-machine-turn-on = Attiva lì

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = Issue con { $marker }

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
# When the default or a repository's Machine changed under the dialog.
choose-machine-stale = Il luogo in cui vengono eseguite le automazioni è cambiato dopo l'apertura di questa finestra, quindi non è stato modificato altro. Chiudila e scegli di nuovo.
# After a refusal, when some switches were turned before it. $names are automations.
choose-machine-switched = Questi interruttori su { $machine } erano già stati modificati: { $names }.
choose-machine-move-default = { $count ->
        [one] { $machine } finisce il lavoro già avviato.
       *[other] { $machine } finiscono il lavoro già avviato.
    }
choose-machine-moves = { $count ->
        [one] Si sposta { $repositories }.
       *[other] Si spostano questi repository: { $repositories }.
    }
