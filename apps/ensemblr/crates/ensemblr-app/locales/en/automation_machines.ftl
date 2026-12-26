## Every word about the one Machine that runs a Fleet's automations (ADR 0276): Repository → Scripts, Settings → Environments, the dialogs and the notices.

# The section of Repository → Scripts.
automation-machines-title = Where automations run

# Opens the Fleet section of Settings.
automation-machines-change = Change

# Opens the Fleet section while no Machine is chosen.
automation-machines-choose = Choose a Machine

# Over the rows. $machine is the selected Machine.
automation-machines-line-runs = Automations run on { $machine }, for every repository.

# Over the rows while the selected Machine waits. $machine is that one, $stopping the names it waits for, $count how many.
automation-machines-line-moving = { $count ->
    [one] Automations move to { $machine } once { $stopping } has stopped. Work already started there runs to its end.
   *[other] Automations move to { $machine } once { $stopping } have stopped. Work already started there runs to its end.
}

# Over the rows while nothing is chosen.
automation-machines-line-none = No Machine is chosen, so no automation runs.

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = Needs an update

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = Can't be reached

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = Connecting

# A row's pill: the selected Machine lacks the repository.
automation-machines-state-no-repository = No repository

# A row's pill: the Machine finishes its work before another takes over.
automation-machines-state-stopping = Stopping

# A row's pill: the selected Machine waits for another to stop.
automation-machines-state-waiting = Waiting

# A row's pill: the selected Machine hasn't asked its Fleet yet.
automation-machines-state-checking = Checking

# Under a row of another version.
automation-machines-note-older = Until it is updated it can still run what was turned on there.

# Under the selected Machine's row while it can't be reached.
automation-machines-note-nothing-runs = Nothing runs until it is back.

# Under an unreachable Machine that hasn't stopped. $machine is the selected one.
automation-machines-note-waits = { $machine } waits for it.

# Under the selected Machine's row when it lacks the repository.
automation-machines-note-no-repository = This repository isn't on it. Make a Workspace there to clone it.

# Under a row that is stopping. $machine takes over.
automation-machines-note-stopping = It starts nothing new. { $machine } takes over once its work has ended.

# Under the selected Machine's row while it waits. $stopping are the names.
automation-machines-note-waiting = Waiting for { $stopping } to stop.

# Under the selected Machine's row just after it started or woke.
automation-machines-note-checking = It asks the Fleet first, then starts.

# Under a Machine reached over SSH only.
automation-machines-outside = Outside your Fleet: it runs what is turned on there, whichever Machine you choose.

# Over the pane of a Machine outside the Fleet. $machine is it, $selected the selected Machine.
automation-machines-outside-selected = { $machine } isn't in your Fleet, so it can run the same automations as { $selected }.

# The same while nothing is selected. $machine is it.
automation-machines-outside-alone = { $machine } isn't in your Fleet, so it runs what you turn on here by itself.

# A Machine lacks a tracker account. $tracker is Linear or Kaneo.
automation-machines-lacks-tracker = Not signed in to { $tracker } there. Connect it in Settings, Integrations.

# A Machine lacks a forge sign-in. $forge is GitHub or GitLab; the command follows.
automation-machines-lacks-forge = Needs a { $forge } sign-in to pick up issues.

# The label of a Machine's limit picker.
automation-machines-limit-label = At once

# The limit picker's first choice.
automation-machines-limit-as-set = As set

# What the first choice means.
automation-machines-limit-as-set-detail = What each repository says

# Under the rows.
automation-machines-limit-hint = At once: how many issues of one repository a Machine works on. It applies to every repository there and changes no file.

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = { $machine } can't be reached.

# A switch's tooltip: the app is dialing the runner, or it hasn't answered yet. $machine is it.
automation-machines-held-connecting = Connecting to { $machine }.

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = This repository isn't on { $machine }.

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = { $machine } needs an update.

# The notice shown once after the upgrade.
automation-machines-notice = Your automations have stopped: a Fleet now runs them on one Machine.

# The notice's button.
automation-machines-notice-button = Choose a Machine

# In "Copy settings to…".
automation-machines-copy-note = Which automations are on, and which Machine runs them, stay as they are.

# The Fleet's card.
runs-on-title = Automations run on

# Under it.
runs-on-body = Only this Machine runs automations and picks up issues, for every repository. When it is off, nothing runs.

# The picker while nothing is chosen.
runs-on-choose = Choose a Machine

# An alert while automations were on and nothing is chosen.
runs-on-stopped = Your automations have stopped. Choose the Machine that runs them.

# An alert while a reachable Machine hasn't stopped. $machine is it.
runs-on-waiting = Waiting for { $machine } to stop. Work already started there runs to its end.

# The same when it can't be reached.
runs-on-waiting-unreachable = Waiting for { $machine } to stop. It can't be reached.

# The same when it runs another Ensemblr version.
runs-on-waiting-older = Waiting for { $machine } to stop. It needs an update.

# Stops waiting for an unreachable Machine.
runs-on-give-up = It won't come back

# An alert about a member on another version. $machine is it.
runs-on-older = { $machine } runs another Ensemblr version and can still run what was turned on there. The rule holds once it is updated.

# Opens the four limits.
runs-on-limits = Limits of this choice

# A limit of the one-Machine rule.
runs-on-limit-removed = A Machine you removed or gave up on starts runs until it hears of it. What it has already started runs to its end.

# A limit of the one-Machine rule.
runs-on-limit-apart = Machines that haven't met run by themselves, and finish what was running when they meet. Two choices made on Machines that can't reach each other can both run until they meet.

# A limit of the one-Machine rule.
runs-on-limit-again = After a move, an issue that is ready again, or a Session you resume on the old Machine, can lead to a second start.

# A limit of the one-Machine rule.
runs-on-limit-backup = A Machine restored from an old backup can believe it is still chosen until it reaches the Fleet.

# The question's title. $machine is the one given up on.
give-up-title = { $machine } won't come back?

# Its body. $selected stops waiting for $machine.
give-up-body = { $selected } stops waiting for it. If { $machine } is still on somewhere, it can start automations too until it reaches your Fleet again. What it has already started runs to its end.

# The same while no Machine is chosen. $machine is the one given up on.
give-up-body-alone = Your Fleet stops waiting for it. If { $machine } is still on somewhere, it can start automations too until it reaches your Fleet again. What it has already started runs to its end.

# Its button.
give-up-ok = Stop waiting for it

# Members that can't be reached now. $machines are their names.
give-up-unreachable = { $machines } can't be reached now and will hear of this later. Don't choose another Machine there meanwhile.

# Added to the removal of the selected Machine. $machine is it.
give-up-remove-selected = Automations run on it, and stop until you choose another Machine. If { $machine } is still on somewhere, it can start them until it reaches your Fleet again. What it has already started runs to its end.

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = Run automations on { $machine }?

# Its first sentence on a move. $machine runs them now.
choose-machine-move = { $machine } stops first. Work already started there runs to its end.

# Its first sentence on a first choice.
choose-machine-first = No other Machine of your Fleet runs automations from then on.

# Over the list of automations.
choose-machine-turn-on = Turn on there

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = Issues marked { $marker }

# Repositories the chosen Machine doesn't have. $machine is it, $repositories their names.
choose-machine-missing = Not on { $machine }: { $repositories }

# The button. $machine is the one chosen.
choose-machine-ok = Run on { $machine }

# The button while it works.
choose-machine-working = Turning on…

# While the automations are read. $machine is the one chosen.
choose-machine-reading = Reading what { $machine } can run…

# The Machine declares none. $machine is it.
choose-machine-empty = No repository on { $machine } declares an automation yet.

# The automations couldn't be read. $machine is it.
choose-machine-failed = Couldn't read { $machine }'s automations.

# The Machine selected now didn't answer. $machine is it.
choose-machine-selected-unread = Couldn't read what runs on { $machine } now.

# An automation changed while the dialog was open. $name is the automation.
choose-machine-changed = { $name } changed while you were looking. Check it again.
