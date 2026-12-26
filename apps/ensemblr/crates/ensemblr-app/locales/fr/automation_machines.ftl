## Every word about the one Machine that runs a Fleet's automations (ADR 0276): Repository → Scripts, Settings → Environments, the dialogs and the notices.

# The section of Repository → Scripts.
automation-machines-title = Où s'exécutent les automatisations

# Opens the Fleet section of Settings.
automation-machines-change = Modifier

# Opens the Fleet section while no Machine is chosen.
automation-machines-choose = Choisir une machine

# Over the rows. $machine is the selected Machine.
automation-machines-line-runs = Les automatisations s'exécutent sur { $machine }, pour tous les dépôts.

# Over the rows while the selected Machine waits. $machine is that one, $stopping the names it waits for, $count how many.
automation-machines-line-moving = { $count ->
    [one] Les automatisations passeront sur { $machine } dès que { $stopping } se sera arrêtée. Le travail déjà commencé là-bas va à son terme.
   *[other] Les automatisations passeront sur { $machine } dès que { $stopping } se seront arrêtées. Le travail déjà commencé là-bas va à son terme.
}

# Over the rows while nothing is chosen.
automation-machines-line-none = Aucune machine n'est choisie, aucune automatisation ne s'exécute.

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = Mise à jour requise

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = Injoignable

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = Connexion

# A row's pill: the selected Machine lacks the repository.
automation-machines-state-no-repository = Dépôt absent

# A row's pill: the Machine finishes its work before another takes over.
automation-machines-state-stopping = Arrêt en cours

# A row's pill: the selected Machine waits for another to stop.
automation-machines-state-waiting = En attente

# A row's pill: the selected Machine hasn't asked its Fleet yet.
automation-machines-state-checking = Vérification

# Under a row of another version.
automation-machines-note-older = Tant qu'elle n'est pas mise à jour, elle peut encore exécuter ce qui y a été activé.

# Under the selected Machine's row while it can't be reached.
automation-machines-note-nothing-runs = Rien ne s'exécute avant son retour.

# Under an unreachable Machine that hasn't stopped. $machine is the selected one.
automation-machines-note-waits = { $machine } l'attend.

# Under the selected Machine's row when it lacks the repository.
automation-machines-note-no-repository = Ce dépôt n'y est pas. Créez-y un espace de travail pour le cloner.

# Under a row that is stopping. $machine takes over.
automation-machines-note-stopping = Elle ne démarre rien de nouveau. { $machine } prend le relais une fois son travail terminé.

# Under the selected Machine's row while it waits. $stopping are the names.
automation-machines-note-waiting = En attente de l'arrêt de { $stopping }.

# Under the selected Machine's row just after it started or woke.
automation-machines-note-checking = Elle interroge d'abord la flotte, puis commence.

# Under a Machine reached over SSH only.
automation-machines-outside = Hors de votre flotte : elle exécute ce qui y est activé, quelle que soit la machine choisie.

# Over the pane of a Machine outside the Fleet. $machine is it, $selected the selected Machine.
automation-machines-outside-selected = { $machine } n'est pas dans votre flotte, elle peut donc exécuter les mêmes automatisations que { $selected }.

# The same while nothing is selected. $machine is it.
automation-machines-outside-alone = { $machine } n'est pas dans votre flotte, elle exécute donc seule ce que vous activez ici.

# A Machine lacks a tracker account. $tracker is Linear or Kaneo.
automation-machines-lacks-tracker = Pas connectée à { $tracker } là-bas. Connectez-le dans Réglages, Intégrations.

# A Machine lacks a forge sign-in. $forge is GitHub or GitLab; the command follows.
automation-machines-lacks-forge = Nécessite une connexion à { $forge } pour prendre des tickets.

# The label of a Machine's limit picker.
automation-machines-limit-label = En parallèle

# The limit picker's first choice.
automation-machines-limit-as-set = Comme défini

# What the first choice means.
automation-machines-limit-as-set-detail = Ce que dit chaque dépôt

# Under the rows.
automation-machines-limit-hint = En parallèle : sur combien de tickets d'un dépôt travaille une machine. S'applique à tous ses dépôts et ne modifie aucun fichier.

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = { $machine } est injoignable.
automation-machines-held-connecting = Connexion à { $machine }.

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = Ce dépôt n'est pas sur { $machine }.

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = { $machine } doit être mise à jour.

# The notice shown once after the upgrade.
automation-machines-notice = Vos automatisations sont arrêtées : une flotte les exécute désormais sur une seule machine.

# The notice's button.
automation-machines-notice-button = Choisir une machine

# In "Copy settings to…".
automation-machines-copy-note = Les automatisations activées et la machine qui les exécute ne changent pas.

# The Fleet's card.
runs-on-title = Les automatisations s'exécutent sur

# Under it.
runs-on-body = Seule cette machine exécute les automatisations et prend les tickets, pour tous les dépôts. Éteinte, rien ne s'exécute.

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
runs-on-give-up = Elle ne reviendra pas

# An alert about a member on another version. $machine is it.
runs-on-older = { $machine } utilise une autre version d'Ensemblr et peut encore exécuter ce qui y a été activé. La règle vaut une fois qu'elle est mise à jour.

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
give-up-title = { $machine } ne reviendra pas ?

# Its body. $selected stops waiting for $machine.
give-up-body = { $selected } cesse de l'attendre. Si { $machine } est encore allumée quelque part, elle peut aussi lancer des automatisations jusqu'à ce qu'elle rejoigne votre flotte. Ce qu'elle a déjà lancé va à son terme.
give-up-body-alone = Votre flotte cesse de l'attendre. Si { $machine } est encore allumée quelque part, elle peut aussi lancer des automatisations jusqu'à ce qu'elle rejoigne votre flotte. Ce qu'elle a déjà lancé va à son terme.

# Its button.
give-up-ok = Ne plus l'attendre

# Members that can't be reached now. $machines are their names.
give-up-unreachable = { $machines } est injoignable pour l'instant et l'apprendra plus tard. D'ici là, n'y choisissez pas d'autre machine.

# Added to the removal of the selected Machine. $machine is it.
give-up-remove-selected = Les automatisations s'exécutent sur elle et s'arrêtent jusqu'à ce que vous choisissiez une autre machine. Si { $machine } est encore allumée quelque part, elle peut les lancer jusqu'à ce qu'elle rejoigne votre flotte. Ce qu'elle a déjà lancé va à son terme.

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = Exécuter les automatisations sur { $machine } ?

# Its first sentence on a move. $machine runs them now.
choose-machine-move = { $machine } s'arrête d'abord. Le travail déjà commencé là-bas va à son terme.

# Its first sentence on a first choice.
choose-machine-first = Dès lors, aucune autre machine de votre flotte n'exécute d'automatisations.

# Over the list of automations.
choose-machine-turn-on = Activer là-bas

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = Tickets marqués { $marker }

# Repositories the chosen Machine doesn't have. $machine is it, $repositories their names.
choose-machine-missing = Absents de { $machine } : { $repositories }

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
