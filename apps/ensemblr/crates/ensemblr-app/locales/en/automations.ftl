## Every word of a Project's automations (ADR 0250): the section's rows, their refusals and the lines that name an automation elsewhere.

# The Automations section's title.
automations-title = Automations

# What the section is for, under its title.

# The Project declares no automation.

# The automations are on their way.
automations-loading = Reading the automations…

# An automation that has no run to show yet.
automations-never-ran = Hasn't run yet

# What an automation does changed while the section was open. $name is the automation.
automations-notice-changed = { $name } changed while you were looking. What it runs now is shown; check it before you turn it on.

# The Project's automation checkout couldn't be updated. $reason is the daemon's reason.
automations-fetch-error = Couldn't get the latest settings from the git remote: { $reason }. Nothing new starts until that works. The rows show the last version read.

# How often an automation fires. $every is a span such as 15m.
automations-every = Every { $every }

# How long a run may take before it is stopped. $timeout is a span such as 1h.
automations-timeout = Stops after { $timeout }

# State chip: the automation is off.

# State chip: the automation is on.

# State chip: the declared command is not the one that was turned on.

# State chip: the latest run failed.

# Why a changed automation does not run.

# When the next run is due. $span is the time from now, such as 12m.

# A run's outcome: waiting in the Compute queue.
automations-outcome-queued = Queued

# A run's outcome: running now.
automations-outcome-running = Running

# A run's outcome: it succeeded.
automations-outcome-succeeded = Succeeded

# A run's outcome: it failed.
automations-outcome-failed = Failed

# A run's outcome: it ran out of time.
automations-outcome-timed-out = Timed out

# A run's outcome: it was cancelled.
automations-outcome-cancelled = Cancelled

# A run's outcome: the checkout couldn't be fetched, so nothing ran.
automations-outcome-fetch-failed = Fetch failed

# The latest run. $outcome is its outcome, $span how long ago, such as 3h.
automations-last-run = { $outcome } { $span } ago

# The latest run, with the code its command exited with. $outcome, $span, $code.
automations-last-run-exit = { $outcome } { $span } ago · exit { $code }

# The switch's label and tooltip. $name is the automation.
automations-switch = Run { $name } on its interval

# Opens the latest run's log.

# Runs an automation now.
automations-run-now = Run now

# Run now's tooltip while it can run.

# Run now's tooltip while the automation is off.

# Run now's tooltip while what it does changed.

# Run now's tooltip while a run holds the Project.
automations-run-now-busy = A run holds this Project. Wait until it ends.

# The log is on its way.
automations-log-loading = Reading the log…

# The run wrote nothing.
automations-log-empty = The run wrote nothing.

# Only the end of the log is shown.
automations-log-truncated = The log is cut: only its end is shown.

# Closes the log panel.
automations-log-close = Close

# What a Session an automation's run started says of its start. $name is the automation.
automations-started-by = Started by automation { $name }

# What a compute-queue job of an automation is for, in place of a Workspace's name.
automations-job-place = automation { $project }/{ $automation }

# The title of a compute-queue job of an automation, in place of the label a Workspace job carries.
automations-job-title = automation { $automation }

# The daemon refused: no such automation. $name.
automations-failure-unknown = No automation { $name } is declared.

# The daemon refused: the automation checkout isn't ready. $reason.
automations-failure-no-checkout = The Project's automation checkout isn't ready: { $reason }

# The daemon refused: what it does changed since it was shown. $name.
automations-failure-command-changed = { $name } changed since it was shown.
automations-failure-repository-unknown = { $name } wasn't turned on, because the repository it would read can't be identified. { $reason }

# The daemon refused: the automation is off. $name.
automations-failure-off = { $name } is off. Turn it on first.

# The daemon refused: what it does changed since it was turned on. $name.
automations-failure-changed = What { $name } does changed since you turned it on. Turn it on again.

# The daemon refused: a run holds the Project. $running is the automation that runs.
automations-failure-busy = A run of { $running } holds this Project. Wait until it ends.

# The daemon refused: no such run.
automations-failure-unknown-run = That run no longer exists.

# The daemon refused: its store of automations failed.
automations-failure-store-failed = Ensemblr couldn't read or write the automations' state.

# Run now's tooltip and refusal: another Machine runs automations. $machine is it.
automations-held-elsewhere = It runs on { $machine } only.
automations-held-repository-unreadable = { $machine } can't read this repository's git remote. Check the clone there.
automations-held-unknown-work = A pickup's Workspace on { $machine }, { $workspace }, is still open, and which issues it holds can't be read there. Archive that Workspace, or clone its repository again if it is missing.

# The same, and a switch's tooltip: no Machine is chosen.
automations-held-none = Choose which Machine runs automations first.

# Run now's tooltip and refusal: the selected Machine waits. $stopping are the names.
automations-held-waiting = Waiting for { $stopping } to stop.

# Run now's tooltip and refusal: the Machine hasn't asked its Fleet yet.
automations-held-asking = It asks the Fleet first. Try again in a moment.

# Run now's tooltip and refusal: the Machine is leaving its Fleet.
automations-held-leaving = This Machine is leaving its Fleet.

# Run now's tooltip and refusal, the selected Machine's row and the Fleet's card: members don't admit it. $machine is the selected one, $machines the members.
automations-held-turned-away = { $machines } won't let { $machine } in, so { $machine } starts no automations. Check there whether { $machine } was removed from the Fleet. A Machine that is gone for good can be removed from the Fleet.

# The daemon refused: the selection changed while the question was open.
automations-failure-selection-changed = The choice changed meanwhile, so nothing was done.

# The daemon refused: the key names no member.
automations-failure-not-a-member = That Machine isn't in your Fleet any more.
# Why nothing starts: $repository, on $machine, takes the same issues. $source is the kind of what they share and $name its name.
automations-held-shared = { $source ->
        [linear-team] { $repository } on { $machine } takes issues from the same Linear team, { $name }. Both have to run on one Machine.
        [linear-project] { $repository } on { $machine } takes issues from the same Linear project, { $name }. Both have to run on one Machine.
        [kaneo] { $repository } on { $machine } takes issues from the same Kaneo project, { $name }. Both have to run on one Machine.
       *[forge] { $repository } on { $machine } takes issues from { $name } too. Both have to run on one Machine.
    }
