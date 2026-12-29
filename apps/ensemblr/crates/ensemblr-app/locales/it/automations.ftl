## Every word of a Project's automations (ADR 0250): the section's rows, their refusals and the lines that name an automation elsewhere.

# The Automations section's title.
automations-title = Automazioni

# What the section is for, under its title.

# The Project declares no automation.

# The automations are on their way.
automations-loading = Lettura delle automazioni…

# An automation that has no run to show yet.
automations-never-ran = Non ancora eseguita

# An automation's command changed while the section was open. $name is the automation.
automations-notice-changed = { $name } è cambiata mentre guardavi. Viene mostrato ciò che esegue ora; controllalo prima di attivarla.

# The Project's automation checkout couldn't be updated. $reason is the daemon's reason.
automations-fetch-error = Non è stato possibile recuperare le impostazioni più recenti dal remoto git: { $reason }. Finché non riesce, non parte niente di nuovo. Le righe mostrano l'ultima versione letta.

# How often an automation fires. $every is a span such as 15m.
automations-every = Ogni { $every }

# How long a run may take before it is stopped. $timeout is a span such as 1h.
automations-timeout = Si ferma dopo { $timeout }

# State chip: the automation is off.

# State chip: the automation is on.

# State chip: the declared command is not the one that was turned on.

# State chip: the latest run failed.

# Why a changed automation does not run.

# When the next run is due. $span is the time from now, such as 12m.

# A run's outcome: waiting in the Compute queue.
automations-outcome-queued = In coda

# A run's outcome: running now.
automations-outcome-running = In esecuzione

# A run's outcome: it succeeded.
automations-outcome-succeeded = Riuscita

# A run's outcome: it failed.
automations-outcome-failed = Fallita

# A run's outcome: it ran out of time.
automations-outcome-timed-out = Tempo scaduto

# A run's outcome: it was cancelled.
automations-outcome-cancelled = Annullata

# A run's outcome: the checkout couldn't be fetched, so nothing ran.
automations-outcome-fetch-failed = Recupero fallito

# The latest run. $outcome is its outcome, $span how long ago, such as 3h.
automations-last-run = { $outcome } { $span } fa

# The latest run, with the code its command exited with. $outcome, $span, $code.
automations-last-run-exit = { $outcome } { $span } fa · uscita { $code }

# The switch's label and tooltip. $name is the automation.
automations-switch = Esegui { $name } al suo intervallo

# Opens the latest run's log.

# Runs an automation now.
automations-run-now = Esegui ora

# Run now's tooltip while it can run.

# Run now's tooltip while the automation is off.

# Run now's tooltip while the command changed.

# Run now's tooltip while a run holds the Project.
automations-run-now-busy = Un'esecuzione occupa questo progetto. Attendi che finisca.

# The log is on its way.
automations-log-loading = Lettura del log…

# The run wrote nothing.
automations-log-empty = L'esecuzione non ha scritto nulla.

# Only the end of the log is shown.
automations-log-truncated = Il log è tagliato: se ne mostra solo la fine.

# Closes the log panel.
automations-log-close = Chiudi

# What a Session an automation's run started says of its start. $name is the automation.
automations-started-by = Avviata dall'automazione { $name }

# What a compute-queue job of an automation is for, in place of a Workspace's name.
automations-job-place = automazione { $project }/{ $automation }

# The title of a compute-queue job of an automation, in place of the label a Workspace job carries.
automations-job-title = automazione { $automation }

# The daemon refused: no such automation. $name.
automations-failure-unknown = Nessuna automazione { $name } è dichiarata.

# The daemon refused: the automation checkout isn't ready. $reason.
automations-failure-no-checkout = Il checkout delle automazioni del progetto non è pronto: { $reason }

# The daemon refused: the command changed since it was shown. $name.
automations-failure-command-changed = { $name } è cambiata da quando è stata mostrata.
automations-failure-repository-unknown = { $name } non è stata attivata perché non è possibile identificare il repository che leggerebbe. { $reason }

# The daemon refused: the automation is off. $name.
automations-failure-off = { $name } è disattivata. Attivala prima.

# The daemon refused: the command changed since it was turned on. $name.
automations-failure-changed = Ciò che { $name } esegue è cambiato da quando l'hai attivata. Attivala di nuovo.

# The daemon refused: a run holds the Project. $running is the automation that runs.
automations-failure-busy = Un'esecuzione di { $running } occupa questo progetto. Attendi che finisca.

# The daemon refused: no such run.
automations-failure-unknown-run = Quell'esecuzione non esiste più.

# The daemon refused: its store of automations failed.
automations-failure-store-failed = Ensemblr non è riuscito a leggere né a scrivere lo stato delle automazioni.

# Run now's tooltip and refusal: another Machine runs automations. $machine is it.
automations-held-elsewhere = Viene eseguita solo su { $machine }.
automations-held-repository-unreadable = { $machine } non riesce a leggere il remoto git di questo repository. Controlla il clone su quella macchina.
automations-held-unknown-work = Su { $machine } è ancora aperto lo spazio di lavoro { $workspace } di una presa in carico, e lì non si riesce a leggere quali issue tiene. Archivia quello spazio di lavoro o clona di nuovo il suo repository, se manca.

# The same, and a switch's tooltip: no Machine is chosen.
automations-held-none = Scegli prima quale macchina esegue le automazioni.

# Run now's tooltip and refusal: the selected Machine waits. $stopping are the names.
automations-held-waiting = In attesa che si fermi { $stopping }.

# Run now's tooltip and refusal: the Machine hasn't asked its Fleet yet.
automations-held-asking = Prima chiede alla flotta. Riprova tra un momento.

# Run now's tooltip and refusal: the Machine is leaving its Fleet.
automations-held-leaving = Questa macchina sta uscendo dalla sua flotta.

# Run now's tooltip and refusal, the selected Machine's row and the Fleet's card: members don't admit it. $machine is the selected one, $machines the members.
automations-held-turned-away = { $machine } non viene accettata da { $machines }, quindi non avvia nessuna automazione. Controlla su { $machines } se { $machine } è stata rimossa dalla flotta. Una macchina che non tornerà più si può rimuovere dalla flotta.

# The daemon refused: the selection changed while the question was open.
automations-failure-selection-changed = La scelta è cambiata nel frattempo, quindi non è stato fatto nulla.

# The daemon refused: the key names no member.
automations-failure-not-a-member = Quella macchina non è più nella tua flotta.

# Why nothing starts: $repository, on $machine, takes the same issues. $source is the kind of what they share and $name its name.
automations-held-shared = { $source ->
        [linear-team] { $repository } su { $machine } prende issue dallo stesso team Linear, { $name }. Entrambi devono essere eseguiti su una sola macchina.
        [linear-project] { $repository } su { $machine } prende issue dallo stesso progetto Linear, { $name }. Entrambi devono essere eseguiti su una sola macchina.
        [kaneo] { $repository } su { $machine } prende issue dallo stesso progetto Kaneo, { $name }. Entrambi devono essere eseguiti su una sola macchina.
       *[forge] Anche { $repository } su { $machine } prende issue da { $name }. Entrambi devono essere eseguiti su una sola macchina.
    }
