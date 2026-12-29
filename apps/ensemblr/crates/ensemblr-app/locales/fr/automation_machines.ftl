## Every word about the Machines that run a Fleet's automations (ADR 0276, 0316): the Default Machine card of You → Automations, Runs on of Repository → Automations and their dialogs.

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = Mise à jour requise

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = Injoignable

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = Connexion

# The limit picker's first choice.
automation-machines-limit-as-set = Limite par prise en charge

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = { $machine } est injoignable.
automation-machines-held-connecting = Connexion à { $machine }.

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = Ce dépôt n'est pas sur { $machine }.

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = { $machine } doit être mise à jour.

# In "Copy settings to…".
automation-machines-copy-note = Les automatisations activées et la machine qui les exécute ne changent pas.

# The Fleet's card.
runs-on-title = Machine par défaut

# Under it.
runs-on-body = Exécute les automatisations de tous les dépôts qui n'ont pas leur propre machine. Quand elle est éteinte, elles ne s'exécutent pas.

# Over the repositories with a Machine of their own, under the default.
runs-on-except = Sauf

# One of them. $repository is its name, $machine the Machine that runs it.
runs-on-exception = { $repository } sur { $machine }

# One of them whose own Machine left the Fleet, a button that opens its page. $repository is its name.
runs-on-exception-removed = { $repository } : choisissez une machine

# What a sentence calls the repositories without a git remote.
automation-machines-no-remote-repository = un dépôt sans dépôt git distant

# While a Machine hasn't stopped work of another repository that takes the same issues. $machine is it.
runs-on-waiting-shared = En attente que { $machine } arrête son travail sur des tickets que ce dépôt partage.

# The same when it can't be reached.
runs-on-waiting-shared-unreachable = En attente que { $machine } arrête son travail sur des tickets que ce dépôt partage. Elle est injoignable.

# The same when it runs another Ensemblr version.
runs-on-waiting-shared-older = En attente que { $machine } arrête son travail sur des tickets que ce dépôt partage. Elle doit être mise à jour.

# The picker while nothing is chosen.
runs-on-choose = Choisir une machine

# An alert while automations were on and nothing is chosen.
runs-on-stopped = Vos automatisations sont arrêtées. Choisissez la machine qui les exécute.

# An alert while a reachable Machine hasn't stopped. $machine is it.
runs-on-waiting = En attente de l'arrêt de { $machine }. Le travail déjà commencé là-bas va à son terme.

# The same when it can't be reached.
runs-on-waiting-unreachable = En attente de l'arrêt de { $machine }. Elle est injoignable.
runs-on-waiting-older = En attente de l'arrêt de { $machine }. Elle doit être mise à jour.

# Stops waiting for an unreachable Machine.
runs-on-give-up = Ne plus attendre

# An alert about a member on another version. $machine is it.
runs-on-older = { $machine } utilise une autre version d'Ensemblr. Tant qu'elle n'est pas à jour, elle peut encore exécuter ce qui y a été activé.

# Opens the four limits.
runs-on-limits = Limites de ce choix

# A limit of the one-Machine rule.
runs-on-limit-removed = Une machine que vous avez retirée ou abandonnée lance encore des exécutions jusqu'à ce qu'elle l'apprenne. Ce qu'elle a déjà lancé va à son terme.

# A limit of the one-Machine rule.
runs-on-limit-apart = Les machines qui ne se sont pas rencontrées tournent chacune de leur côté et terminent ce qui était en cours quand elles se rencontrent. Deux choix faits sur des machines qui ne se joignent pas peuvent tous deux s'exécuter jusqu'à leur rencontre.

# A limit of the one-Machine rule.
runs-on-limit-again = Après un changement, un ticket de nouveau prêt, ou une session reprise sur l'ancienne machine, peut entraîner un second démarrage.

# A limit of the one-Machine rule.
runs-on-limit-backup = Une machine restaurée depuis une ancienne sauvegarde peut se croire encore choisie jusqu'à ce qu'elle joigne la flotte.

# The question's title. $machine is the one given up on.
give-up-title = Ne plus attendre { $machine } ?

# Its body. $selected stops waiting for it.
give-up-body = Faites-le si elle ne doit plus revenir. { $selected } n'attendra plus son arrêt.
give-up-body-alone = Faites-le si elle ne doit plus revenir. Votre flotte n'attendra plus son arrêt.

# After it, a paragraph of its own: what a Machine that is still on does. $machine is it.
give-up-still-on = Si { $machine } est encore allumée quelque part, elle peut lancer des automatisations jusqu'à ce qu'elle rejoigne votre flotte. Ce qu'elle a déjà lancé va à son terme.

# Its button.
give-up-ok = Ne plus attendre

# Members that can't be reached now. $machines are their names.
give-up-unreachable = { $machines } est injoignable pour l'instant et l'apprendra plus tard. D'ici là, n'y choisissez pas d'autre machine.

# Added to the removal of the selected Machine.
give-up-remove-selected = Les automatisations s'arrêtent jusqu'à ce que vous choisissiez une autre machine.

# Added to the removal of a Machine that repositories chose for themselves. $repositories are their names.
give-up-remove-repositories = Les automatisations de { $repositories } s'arrêtent jusqu'à ce que vous leur choisissiez une autre machine.

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = Exécuter les automatisations sur { $machine } ?

# Its first sentence on a move. $machine runs them now.
choose-machine-move = { $count ->
        [one] { $machine } termine le travail déjà commencé pour { $repositories }. Vos autres dépôts restent où ils sont.
       *[other] { $machine } terminent le travail déjà commencé pour { $repositories }. Vos autres dépôts restent où ils sont.
    }

# The title for repositories with a choice of their own. $repository is their names.
choose-machine-title-repository = Exécuter { $repository } sur { $machine } ?

# The title when they go by the default again. $machine runs the default.
choose-machine-title-follow = Exécuter { $repository } sur { $machine }, la machine par défaut ?

# The first sentence when the repository keeps its Machine and stops following the default.
choose-machine-stays = { $repository } reste sur { $machine } quand la machine par défaut change.

# The first sentence when a repository follows the default on the Machine it has.
choose-machine-follows = { $repository } suit désormais la machine par défaut.

# The first sentence for a repository that no Machine ran yet.
choose-machine-first-repository = Dès lors, aucune autre machine de votre flotte n'exécute { $repository }.

# Under the default's choice: a repository that keeps its own Machine.
choose-machine-stays-own = { $repository } reste sur { $machine }, sa propre machine.

# The same for a repository whose own Machine left the Fleet.
choose-machine-stays-removed = { $repository } reste à l'arrêt jusqu'à ce que vous lui choisissiez une autre machine.

# The chosen Machine has no clone of the repository.
choose-machine-not-cloned = { $count ->
        [one] { $repository } n'est pas sur { $machine } : ses automatisations ne s'exécutent pas tant que vous n'y créez pas un espace de travail.
       *[other] { $repository } ne sont pas sur { $machine } : leurs automatisations ne s'exécutent pas tant que vous n'y créez pas un espace de travail pour chacun.
    }

# The chosen Machine has the repository, which declares nothing.
choose-machine-empty-repository = { $repository } ne déclare encore aucune automatisation sur { $machine }.

# Why the choice is refused. $first and $second are repositories. $source is the kind of what they share and $name its name.
choose-machine-shared = { $source ->
        [linear-team] { $first } et { $second } prennent des tickets de la même équipe Linear, { $name }. Ils doivent s'exécuter sur une seule machine.
        [linear-project] { $first } et { $second } prennent des tickets du même projet Linear, { $name }. Ils doivent s'exécuter sur une seule machine.
        [kaneo] { $first } et { $second } prennent des tickets du même projet Kaneo, { $name }. Ils doivent s'exécuter sur une seule machine.
       *[forge] { $first } et { $second } prennent tous deux des tickets de { $name }. Ils doivent s'exécuter sur une seule machine.
    }

# The other ways out. Issues is the Repository page of that name.
choose-machine-shared-fix = Choisissez { $machine } aussi pour { $second }, ou modifiez ses liens dans Tickets.

# The button that moves the repositories that share issues together. $count is how many they are.
choose-machine-run-together = { $count ->
        [2] Exécuter les deux sur { $machine }
       *[other] Tout exécuter sur { $machine }
    }

# The button that opens a repository's Issues page.
choose-machine-issues-of = Tickets de { $repository }

# Its first sentence on a first choice.
choose-machine-first = Dès lors, aucune autre machine de votre flotte n'exécute d'automatisations.

# Over the list of automations.
choose-machine-turn-on = Activer là-bas

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = Tickets marqués { $marker }

# The button. $machine is the one chosen.
choose-machine-ok = Exécuter sur { $machine }

# The button while it works.
choose-machine-working = Activation…

# While the automations are read. $machine is the one chosen.
choose-machine-reading = Lecture de ce que { $machine } peut exécuter…

# The Machine declares none. $machine is it.
choose-machine-empty = Aucun dépôt sur { $machine } ne déclare encore d'automatisation.

# The automations couldn't be read. $machine is it.
choose-machine-failed = Impossible de lire les automatisations de { $machine }.
choose-machine-selected-unread = Impossible de lire ce qui s'exécute sur { $machine } en ce moment.

# An automation changed while the dialog was open. $name is the automation.
choose-machine-changed = { $name } a changé pendant que vous regardiez. Vérifiez-la de nouveau.
# When the default or a repository's Machine changed under the dialog.
choose-machine-stale = L'endroit où s'exécutent les automatisations a changé après l'ouverture de cette fenêtre ; rien d'autre n'a été modifié. Fermez-la et choisissez de nouveau.
# After a refusal, when some switches were turned before it. $names are automations.
choose-machine-switched = Ces interrupteurs sur { $machine } avaient déjà été modifiés : { $names }.
choose-machine-move-default = { $count ->
        [one] { $machine } termine le travail déjà commencé.
       *[other] { $machine } terminent le travail déjà commencé.
    }
choose-machine-moves = { $count ->
        [one] Ce dépôt change de machine : { $repositories }.
       *[other] Ces dépôts changent de machine : { $repositories }.
    }
