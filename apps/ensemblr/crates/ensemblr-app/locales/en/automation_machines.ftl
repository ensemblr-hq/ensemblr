## Every word about the Machines that run a Fleet's automations (ADR 0276, 0316): the Default Machine card of You → Automations, Runs on of Repository → Automations and their dialogs.

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = Needs an update

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = Can't be reached

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = Connecting

# The limit picker's first choice.
automation-machines-limit-as-set = Use each pickup's limit

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = { $machine } can't be reached.

# A switch's tooltip: the app is dialing the runner, or it hasn't answered yet. $machine is it.
automation-machines-held-connecting = Connecting to { $machine }.

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = This repository isn't on { $machine }.

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = { $machine } needs an update.

# In "Copy settings to…".
automation-machines-copy-note = Which automations are on, and which Machine runs them, stay as they are.

# The Fleet's card.
runs-on-title = Default Machine

# Under it.
runs-on-body = Runs the automations of every repository without a Machine of its own. When it is off, they don't run.

# Over the repositories with a Machine of their own, under the default.
runs-on-except = Except

# One of them. $repository is its name, $machine the Machine that runs it.
runs-on-exception = { $repository } on { $machine }

# One of them whose own Machine left the Fleet, a button that opens its page. $repository is its name.
runs-on-exception-removed = { $repository }: choose a Machine

# What a sentence calls the repositories without a git remote.
automation-machines-no-remote-repository = a repository without a git remote

# While a Machine hasn't stopped work of another repository that takes the same issues. $machine is it.
runs-on-waiting-shared = Waiting for { $machine } to stop its work on issues this repository shares.

# The same when it can't be reached.
runs-on-waiting-shared-unreachable = Waiting for { $machine } to stop its work on issues this repository shares. It can't be reached.

# The same when it runs another Ensemblr version.
runs-on-waiting-shared-older = Waiting for { $machine } to stop its work on issues this repository shares. It needs an update.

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
runs-on-give-up = Stop waiting

# An alert about a member on another version. $machine is it.
runs-on-older = { $machine } runs another Ensemblr version. Until it is updated, it can still run what was turned on there.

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
give-up-title = Stop waiting for { $machine }?

# Its body. $selected stops waiting for it.
give-up-body = Do this if it won't come back. { $selected } then no longer waits for it to stop.

# The same while no Machine is chosen.
give-up-body-alone = Do this if it won't come back. Your Fleet then no longer waits for it to stop.

# After it, a paragraph of its own: what a Machine that is still on does. $machine is it.
give-up-still-on = If { $machine } is still on somewhere, it can start automations until it reaches your Fleet again. What it has started runs to its end.

# Its button.
give-up-ok = Stop waiting

# Members that can't be reached now. $machines are their names.
give-up-unreachable = { $machines } can't be reached now and will hear of this later. Don't choose another Machine there meanwhile.

# Added to the removal of the selected Machine.
give-up-remove-selected = Automations stop until you choose another Machine.

# Added to the removal of a Machine that repositories chose for themselves. $repositories are their names.
give-up-remove-repositories = Automations of { $repositories } stop until you choose another Machine for them.

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = Run automations on { $machine }?

# Its first sentence when named repositories move. $machine runs them now, $count is how many Machines that names, $repositories are the names.
choose-machine-move = { $count ->
        [one] { $machine } finishes the work it already started for { $repositories }. Your other repositories stay where they are.
       *[other] { $machine } finish the work they already started for { $repositories }. Your other repositories stay where they are.
    }

# The title for repositories with a choice of their own. $repository is their names.
choose-machine-title-repository = Run { $repository } on { $machine }?

# The title when they go by the default again. $machine runs the default.
choose-machine-title-follow = Run { $repository } on { $machine }, the default?

# The first sentence when the repository keeps its Machine and stops following the default.
choose-machine-stays = { $repository } stays on { $machine } when the default changes.

# The first sentence when a repository follows the default on the Machine it has.
choose-machine-follows = { $repository } moves with the default from then on.

# The first sentence for a repository that no Machine ran yet.
choose-machine-first-repository = No other Machine of your Fleet runs { $repository } from then on.

# Under the default's choice: a repository that keeps its own Machine.
choose-machine-stays-own = { $repository } stays on { $machine }, its own Machine.

# The same for a repository whose own Machine left the Fleet.
choose-machine-stays-removed = { $repository } stays stopped until you choose another Machine for it.

# The chosen Machine has no clone of these repositories. $repository are their names, $count how many.
choose-machine-not-cloned = { $count ->
        [one] { $repository } isn't on { $machine }, so its automations don't run until you make a Workspace there.
       *[other] { $repository } aren't on { $machine }, so their automations don't run until you make a Workspace for each there.
    }

# The chosen Machine has the repository, which declares nothing.
choose-machine-empty-repository = { $repository } declares no automation on { $machine } yet.

# Why the choice is refused. $first and $second are repositories. $source is the kind of what they share and $name its name.
choose-machine-shared = { $source ->
        [linear-team] { $first } and { $second } take issues from the same Linear team, { $name }. They have to run on one Machine.
        [linear-project] { $first } and { $second } take issues from the same Linear project, { $name }. They have to run on one Machine.
        [kaneo] { $first } and { $second } take issues from the same Kaneo project, { $name }. They have to run on one Machine.
       *[forge] { $first } and { $second } both take issues from { $name }. They have to run on one Machine.
    }

# The other ways out. Issues is the Repository page of that name.
choose-machine-shared-fix = Choose { $machine } for { $second } too, or change its links under Issues.

# The button that moves the repositories that share issues together. $count is how many they are.
choose-machine-run-together = { $count ->
        [2] Run both on { $machine }
       *[other] Run all on { $machine }
    }

# The button that opens a repository's Issues page.
choose-machine-issues-of = Issues of { $repository }

# Its first sentence on a first choice.
choose-machine-first = No other Machine of your Fleet runs automations from then on.

# Over the list of automations.
choose-machine-turn-on = Turn on there

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = Issues marked { $marker }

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
# When the default or a repository's Machine changed under the dialog.
choose-machine-stale = Where automations run changed after you opened this, so nothing more was changed. Close this and choose again.
# After a refusal, when some switches were turned before it. $names are automations.
choose-machine-switched = These switches on { $machine } were already changed: { $names }.
# The same when the default moves. $machine runs it now, $count is how many Machines that names.
choose-machine-move-default = { $count ->
        [one] { $machine } finishes the work it already started.
       *[other] { $machine } finish the work they already started.
    }
# After it: the $count repositories that go by the default and declare automations. $repositories are their names.
choose-machine-moves = { $count ->
        [one] This moves { $repositories }.
       *[other] These repositories move: { $repositories }.
    }
