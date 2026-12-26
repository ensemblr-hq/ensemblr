## Every word about the one Machine that runs a Fleet's automations (ADR 0276): Repository → Scripts, Settings → Environments, the dialogs and the notices.

# The section of Repository → Scripts.
automation-machines-title = Wo Automatisierungen laufen

# Opens the Fleet section of Settings.
automation-machines-change = Ändern

# Opens the Fleet section while no Machine is chosen.
automation-machines-choose = Rechner wählen

# Over the rows. $machine is the selected Machine.
automation-machines-line-runs = Automatisierungen laufen auf { $machine }, für alle Repositorys.

# Over the rows while the selected Machine waits. $machine is that one, $stopping the names it waits for, $count how many.
automation-machines-line-moving = { $count ->
    [one] Automatisierungen wechseln zu { $machine }, sobald { $stopping } angehalten hat. Dort begonnene Arbeit läuft zu Ende.
   *[other] Automatisierungen wechseln zu { $machine }, sobald { $stopping } angehalten haben. Dort begonnene Arbeit läuft zu Ende.
}

# Over the rows while nothing is chosen.
automation-machines-line-none = Kein Rechner ist gewählt, deshalb läuft keine Automatisierung.

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = Update nötig

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = Nicht erreichbar

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = Verbindet

# A row's pill: the selected Machine lacks the repository.
automation-machines-state-no-repository = Kein Repository

# A row's pill: the Machine finishes its work before another takes over.
automation-machines-state-stopping = Hält an

# A row's pill: the selected Machine waits for another to stop.
automation-machines-state-waiting = Wartet

# A row's pill: the selected Machine hasn't asked its Fleet yet.
automation-machines-state-checking = Prüft

# Under a row of another version.
automation-machines-note-older = Bis zum Update kann er weiter ausführen, was dort eingeschaltet wurde.

# Under the selected Machine's row while it can't be reached.
automation-machines-note-nothing-runs = Bis er wieder da ist, läuft nichts.

# Under an unreachable Machine that hasn't stopped. $machine is the selected one.
automation-machines-note-waits = { $machine } wartet auf ihn.

# Under the selected Machine's row when it lacks the repository.
automation-machines-note-no-repository = Dieses Repository liegt dort nicht. Legen Sie dort einen Workspace an, um es zu klonen.

# Under a row that is stopping. $machine takes over.
automation-machines-note-stopping = Er startet nichts Neues. { $machine } übernimmt, sobald seine Arbeit beendet ist.

# Under the selected Machine's row while it waits. $stopping are the names.
automation-machines-note-waiting = Wartet, bis { $stopping } angehalten ist.

# Under the selected Machine's row just after it started or woke.
automation-machines-note-checking = Er fragt zuerst die Flotte, dann beginnt er.

# Under a Machine reached over SSH only.
automation-machines-outside = Nicht in Ihrer Flotte: Er führt aus, was dort eingeschaltet ist, egal welchen Rechner Sie wählen.

# Over the pane of a Machine outside the Fleet. $machine is it, $selected the selected Machine.
automation-machines-outside-selected = { $machine } ist nicht in Ihrer Flotte und kann deshalb dieselben Automatisierungen ausführen wie { $selected }.

# The same while nothing is selected. $machine is it.
automation-machines-outside-alone = { $machine } ist nicht in Ihrer Flotte und führt deshalb selbstständig aus, was Sie hier einschalten.

# A Machine lacks a tracker account. $tracker is Linear or Kaneo.
automation-machines-lacks-tracker = Dort nicht bei { $tracker } angemeldet. Verbinden Sie es in den Einstellungen unter Integrationen.

# A Machine lacks a forge sign-in. $forge is GitHub or GitLab; the command follows.
automation-machines-lacks-forge = Braucht eine { $forge }-Anmeldung, um Issues aufzugreifen.

# The label of a Machine's limit picker.
automation-machines-limit-label = Gleichzeitig

# The limit picker's first choice.
automation-machines-limit-as-set = Wie festgelegt

# What the first choice means.
automation-machines-limit-as-set-detail = Was jedes Repository vorgibt

# Under the rows.
automation-machines-limit-hint = Gleichzeitig: an wie vielen Issues eines Repositorys ein Rechner arbeitet. Gilt dort für alle Repositorys und ändert keine Datei.

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = { $machine } ist nicht erreichbar.
automation-machines-held-connecting = Verbindung mit { $machine } wird hergestellt.

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = Dieses Repository liegt nicht auf { $machine }.

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = { $machine } braucht ein Update.

# The notice shown once after the upgrade.
automation-machines-notice = Ihre Automatisierungen sind angehalten: Eine Flotte führt sie jetzt auf einem einzigen Rechner aus.

# The notice's button.
automation-machines-notice-button = Rechner wählen

# In "Copy settings to…".
automation-machines-copy-note = Welche Automatisierungen an sind und welcher Rechner sie ausführt, bleibt unverändert.

# The Fleet's card.
runs-on-title = Automatisierungen laufen auf

# Under it.
runs-on-body = Nur dieser Rechner führt Automatisierungen aus und greift Issues auf, für alle Repositorys. Ist er aus, läuft nichts.

# The picker while nothing is chosen.
runs-on-choose = Rechner wählen

# An alert while automations were on and nothing is chosen.
runs-on-stopped = Ihre Automatisierungen sind angehalten. Wählen Sie den Rechner, der sie ausführt.

# An alert while a reachable Machine hasn't stopped. $machine is it.
runs-on-waiting = Wartet, bis { $machine } angehalten ist. Dort begonnene Arbeit läuft zu Ende.

# The same when it can't be reached.
runs-on-waiting-unreachable = Wartet, bis { $machine } angehalten ist. Er ist nicht erreichbar.
runs-on-waiting-older = Wartet, bis { $machine } angehalten ist. Er braucht ein Update.

# Stops waiting for an unreachable Machine.
runs-on-give-up = Er kommt nicht zurück

# An alert about a member on another version. $machine is it.
runs-on-older = { $machine } läuft mit einer anderen Ensemblr-Version und kann weiter ausführen, was dort eingeschaltet wurde. Die Regel gilt, sobald er aktualisiert ist.

# Opens the four limits.
runs-on-limits = Grenzen dieser Wahl

# A limit of the one-Machine rule.
runs-on-limit-removed = Ein Rechner, den Sie entfernt oder aufgegeben haben, startet weiter Läufe, bis er davon erfährt. Was er schon gestartet hat, läuft zu Ende.

# A limit of the one-Machine rule.
runs-on-limit-apart = Rechner, die sich noch nicht kennen, laufen für sich und bringen beim Zusammentreffen Begonnenes zu Ende. Zwei Wahlen auf Rechnern, die sich nicht erreichen, können beide laufen, bis sie sich treffen.

# A limit of the one-Machine rule.
runs-on-limit-again = Nach einem Wechsel kann ein wieder bereites Issue oder eine auf dem alten Rechner fortgesetzte Sitzung zu einem zweiten Start führen.

# A limit of the one-Machine rule.
runs-on-limit-backup = Ein aus einer alten Sicherung wiederhergestellter Rechner kann sich für noch gewählt halten, bis er die Flotte erreicht.

# The question's title. $machine is the one given up on.
give-up-title = Kommt { $machine } nicht zurück?

# Its body. $selected stops waiting for $machine.
give-up-body = { $selected } wartet dann nicht mehr. Ist { $machine } noch irgendwo an, kann er ebenfalls Automatisierungen starten, bis er Ihre Flotte wieder erreicht. Was er schon gestartet hat, läuft zu Ende.
give-up-body-alone = Ihre Flotte wartet dann nicht mehr. Ist { $machine } noch irgendwo an, kann er ebenfalls Automatisierungen starten, bis er Ihre Flotte wieder erreicht. Was er schon gestartet hat, läuft zu Ende.

# Its button.
give-up-ok = Nicht mehr warten

# Members that can't be reached now. $machines are their names.
give-up-unreachable = { $machines } ist gerade nicht erreichbar und erfährt später davon. Wählen Sie in der Zwischenzeit dort keinen anderen Rechner.

# Added to the removal of the selected Machine. $machine is it.
give-up-remove-selected = Automatisierungen laufen auf ihm und halten an, bis Sie einen anderen Rechner wählen. Ist { $machine } noch irgendwo an, kann er sie starten, bis er Ihre Flotte wieder erreicht. Was er schon gestartet hat, läuft zu Ende.

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = Automatisierungen auf { $machine } ausführen?

# Its first sentence on a move. $machine runs them now.
choose-machine-move = Zuerst hält { $machine } an. Dort begonnene Arbeit läuft zu Ende.

# Its first sentence on a first choice.
choose-machine-first = Von da an führt kein anderer Rechner Ihrer Flotte Automatisierungen aus.

# Over the list of automations.
choose-machine-turn-on = Dort einschalten

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = Issues mit { $marker }

# Repositories the chosen Machine doesn't have. $machine is it, $repositories their names.
choose-machine-missing = Nicht auf { $machine }: { $repositories }

# The button. $machine is the one chosen.
choose-machine-ok = Auf { $machine } ausführen

# The button while it works.
choose-machine-working = Wird eingeschaltet…

# While the automations are read. $machine is the one chosen.
choose-machine-reading = Liest, was { $machine } ausführen kann…

# The Machine declares none. $machine is it.
choose-machine-empty = Noch kein Repository auf { $machine } deklariert eine Automatisierung.

# The automations couldn't be read. $machine is it.
choose-machine-failed = Die Automatisierungen von { $machine } konnten nicht gelesen werden.
choose-machine-selected-unread = Was gerade auf { $machine } läuft, konnte nicht gelesen werden.

# An automation changed while the dialog was open. $name is the automation.
choose-machine-changed = { $name } hat sich geändert, während der Dialog offen war. Prüfen Sie die Automatisierung noch einmal.
