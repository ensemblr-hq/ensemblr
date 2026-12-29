## Every word about the Machines that run a Fleet's automations (ADR 0276, 0316): the Default Machine card of You → Automations, Runs on of Repository → Automations and their dialogs.

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = Update nötig

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = Nicht erreichbar

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = Verbindet

# The limit picker's first choice.
automation-machines-limit-as-set = Limit je Übernahme

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = { $machine } ist nicht erreichbar.
automation-machines-held-connecting = Verbindung mit { $machine } wird hergestellt.

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = Dieses Repository liegt nicht auf { $machine }.

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = { $machine } braucht ein Update.

# In "Copy settings to…".
automation-machines-copy-note = Welche Automatisierungen an sind und welcher Rechner sie ausführt, bleibt unverändert.

# The Fleet's card.
runs-on-title = Standardrechner

# Under it.
runs-on-body = Führt die Automatisierungen aller Repositorys aus, die keinen eigenen Rechner haben. Ist er aus, laufen sie nicht.

# Over the repositories with a Machine of their own, under the default.
runs-on-except = Außer

# One of them. $repository is its name, $machine the Machine that runs it.
runs-on-exception = { $repository } auf { $machine }

# One of them whose own Machine left the Fleet, a button that opens its page. $repository is its name.
runs-on-exception-removed = { $repository }: Rechner wählen

# What a sentence calls the repositories without a git remote.
automation-machines-no-remote-repository = ein Repository ohne Git-Remote

# While a Machine hasn't stopped work of another repository that takes the same issues. $machine is it.
runs-on-waiting-shared = Wartet, bis { $machine } die Arbeit an gemeinsamen Issues beendet hat.

# The same when it can't be reached.
runs-on-waiting-shared-unreachable = Wartet, bis { $machine } die Arbeit an gemeinsamen Issues beendet hat. Der Rechner ist nicht erreichbar.

# The same when it runs another Ensemblr version.
runs-on-waiting-shared-older = Wartet, bis { $machine } die Arbeit an gemeinsamen Issues beendet hat. Der Rechner braucht ein Update.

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
runs-on-give-up = Nicht mehr warten

# An alert about a member on another version. $machine is it.
runs-on-older = { $machine } läuft mit einer anderen Ensemblr-Version. Bis er aktualisiert ist, kann er weiter ausführen, was dort eingeschaltet wurde.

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
give-up-title = Nicht mehr auf { $machine } warten?

# Its body. $selected stops waiting for it.
give-up-body = Tun Sie das, wenn er nicht zurückkommt. { $selected } wartet dann nicht mehr darauf, dass er anhält.
give-up-body-alone = Tun Sie das, wenn er nicht zurückkommt. Ihre Flotte wartet dann nicht mehr darauf, dass er anhält.

# After it, a paragraph of its own: what a Machine that is still on does. $machine is it.
give-up-still-on = Ist { $machine } noch irgendwo an, kann er Automatisierungen starten, bis er Ihre Flotte wieder erreicht. Schon Gestartetes läuft zu Ende.

# Its button.
give-up-ok = Nicht mehr warten

# Members that can't be reached now. $machines are their names.
give-up-unreachable = { $machines } ist gerade nicht erreichbar und erfährt später davon. Wählen Sie in der Zwischenzeit dort keinen anderen Rechner.

# Added to the removal of the selected Machine.
give-up-remove-selected = Automatisierungen ruhen, bis Sie einen Rechner wählen.

# Added to the removal of a Machine that repositories chose for themselves. $repositories are their names.
give-up-remove-repositories = Automatisierungen von { $repositories } ruhen, bis Sie dafür einen anderen Rechner wählen.

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = Automatisierungen auf { $machine } ausführen?

# Its first sentence on a move. $machine runs them now.
choose-machine-move = { $count ->
        [one] { $machine } bringt die Arbeit zu Ende, die dort für { $repositories } schon begonnen hat. Ihre anderen Repositorys bleiben, wo sie sind.
       *[other] { $machine } bringen die Arbeit zu Ende, die dort für { $repositories } schon begonnen hat. Ihre anderen Repositorys bleiben, wo sie sind.
    }

# The title for repositories with a choice of their own. $repository is their names.
choose-machine-title-repository = { $repository } auf { $machine } ausführen?

# The title when they go by the default again. $machine runs the default.
choose-machine-title-follow = { $repository } auf dem Standardrechner { $machine } ausführen?

# The first sentence when the repository keeps its Machine and stops following the default.
choose-machine-stays = { $repository } bleibt auf { $machine }, wenn sich der Standard ändert.

# The first sentence when a repository follows the default on the Machine it has.
choose-machine-follows = { $repository } folgt von da an dem Standard.

# The first sentence for a repository that no Machine ran yet.
choose-machine-first-repository = Von da an führt kein anderer Rechner Ihrer Flotte { $repository } aus.

# Under the default's choice: a repository that keeps its own Machine.
choose-machine-stays-own = { $repository } bleibt auf dem eigenen Rechner { $machine }.

# The same for a repository whose own Machine left the Fleet.
choose-machine-stays-removed = { $repository } ruht weiter, bis Sie dafür einen anderen Rechner wählen.

# The chosen Machine has no clone of the repository.
choose-machine-not-cloned = { $count ->
        [one] { $repository } ist nicht auf { $machine }. Seine Automatisierungen laufen erst, wenn Sie dort einen Workspace erstellen.
       *[other] { $repository } sind nicht auf { $machine }. Die Automatisierungen laufen erst, wenn Sie dort für jedes einen Workspace erstellen.
    }

# The chosen Machine has the repository, which declares nothing.
choose-machine-empty-repository = { $repository } deklariert auf { $machine } noch keine Automatisierung.

# Why the choice is refused. $first and $second are repositories. $source is the kind of what they share and $name its name.
choose-machine-shared = { $source ->
        [linear-team] { $first } und { $second } nehmen Issues aus demselben Linear-Team, { $name }. Sie müssen auf demselben Rechner laufen.
        [linear-project] { $first } und { $second } nehmen Issues aus demselben Linear-Projekt, { $name }. Sie müssen auf demselben Rechner laufen.
        [kaneo] { $first } und { $second } nehmen Issues aus demselben Kaneo-Projekt, { $name }. Sie müssen auf demselben Rechner laufen.
       *[forge] { $first } und { $second } nehmen beide Issues aus { $name }. Sie müssen auf demselben Rechner laufen.
    }

# The other ways out. Issues is the Repository page of that name.
choose-machine-shared-fix = Wählen Sie { $machine } auch für { $second } oder ändern Sie unter „Issues“ die Verknüpfungen.

# The button that moves the repositories that share issues together. $count is how many they are.
choose-machine-run-together = { $count ->
        [2] Beide auf { $machine } ausführen
       *[other] Alle auf { $machine } ausführen
    }

# The button that opens a repository's Issues page.
choose-machine-issues-of = Issues von { $repository }

# Its first sentence on a first choice.
choose-machine-first = Von da an führt kein anderer Rechner Ihrer Flotte Automatisierungen aus.

# Over the list of automations.
choose-machine-turn-on = Dort einschalten

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = Issues mit { $marker }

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
# When the default or a repository's Machine changed under the dialog.
choose-machine-stale = Wo Automatisierungen laufen, hat sich geändert, nachdem Sie dies geöffnet haben. Es wurde nichts weiter geändert. Schließen Sie den Dialog und wählen Sie erneut.
# After a refusal, when some switches were turned before it. $names are automations.
choose-machine-switched = Diese Schalter auf { $machine } wurden bereits geändert: { $names }.
choose-machine-move-default = { $count ->
        [one] { $machine } bringt die Arbeit zu Ende, die dort schon begonnen hat.
       *[other] { $machine } bringen die Arbeit zu Ende, die dort schon begonnen hat.
    }
choose-machine-moves = { $count ->
        [one] Es zieht um: { $repositories }.
       *[other] Diese Repositorys ziehen um: { $repositories }.
    }
