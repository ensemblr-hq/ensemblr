automations-page-add = Add
automations-page-add-pickup = Issue Pickup…
automations-page-add-command = Scheduled Command…
automations-page-add-pickup-button = Add issue pickup
automations-page-add-command-button = Add scheduled command
automations-page-add-own = Or add your own
automations-page-factory = Set up the factory
automations-page-add-factory = Set Up the Factory
automations-page-factory-button = Set up
automations-page-factory-body = Agents triage your issues and open a pull request for each one that is ready. Setting it up opens a chat in a new Workspace with the message ready: send it, merge the branch, then turn the pickups on here.
automations-page-creating = Creating the Workspace…
automations-page-runs-on = Runs on
automations-page-use-default = Use the default ({ $machine })
automations-page-not-cloned-there = Not cloned there
automations-page-change-default = Change the Default…
automations-page-line-follows = Uses your default Machine. Choose another for this repository only.
automations-page-line-own = Chosen for this repository only. Your default is { $machine }.
automations-page-line-own-alone = Chosen for this repository only.
automations-page-line-no-remote = Without a git remote, this repository always uses the default.
automations-page-line-no-remote-elsewhere = Without a git remote, this repository always uses the default. { $machine } doesn't have it, so nothing runs.
automations-page-line-same-issues = { $first } and { $second } take the same issues, but { $second } runs on { $machine }. Nothing new starts until both run on one Machine.
automations-page-line-stopping-shared = { $count ->
        [one] Starts on { $to } once { $from } has finished its work on issues this repository shares.
       *[other] Starts on { $to } once { $from } have finished their work on issues this repository shares.
    }
automations-page-line-no-fleet = Runs on this Machine.
automations-page-line-outside = { $machine } isn't in your Fleet. It runs what you turn on here, whatever you choose for the others.
automations-page-line-none = No Machine is chosen, so nothing runs.

# Under Runs on: the Machine the user chose for this repository alone was removed from the Fleet.
automations-page-line-removed = The Machine chosen for this repository left your Fleet. Choose another one.
automations-page-line-unreachable = { $machine } can't be reached. It may still be running automations.
automations-page-line-outdated = { $machine } needs an Ensemblr update before it can run this.
automations-page-line-stopping = { $count ->
        [one] Starts on { $to } once { $from } has finished its work here.
       *[other] Starts on { $to } once { $from } have finished their work here.
    }
automations-page-line-asking = { $machine } asks the Fleet first, then starts.
automations-page-line-not-cloned = This repository isn't on { $machine }. Make a Workspace there to clone it.
automations-page-new-workspace = New Workspace
automations-page-issues-from = Issues from
automations-page-edit-in-issues = Edit in Issues
automations-page-source = { $names } · { $tracker }
automations-page-pickups = Issue pickups
automations-page-commands = Scheduled commands
automations-page-marked = Issues marked { $marker }
automations-page-not-merged = Not merged. Commit and merge { $workspace }, then turn it on.
automations-page-open = Open { $workspace }
automations-page-off = Off. Turn it on to run it.
automations-page-off-no-machine = Off. Choose a Machine first.
automations-page-off-connecting = Off. Connecting to { $machine }.
automations-page-off-unreachable = Off.
automations-page-off-outdated = Off. { $machine } needs an update.
automations-page-off-not-cloned = Off. This repository isn't on { $machine }.
automations-page-command-changed = Its command changed. Check it, then turn it on.
automations-page-prompt-changed = Its status or prompt changed. Check it, then turn it on.
automations-page-links-changed = Its Issue links changed. Check them above, then turn it on.
automations-page-repository-changed = Its repository changed. Check it, then turn it on.
automations-page-no-machine = No Machine is chosen.
automations-page-connecting = Connecting to { $machine }.
automations-page-unreachable = { $machine } can't be reached.
automations-page-outdated = { $machine } needs an update.
automations-page-waiting = Waiting for { $machines } to stop.
automations-page-held = Waiting: see Runs on.
automations-page-not-cloned = This repository isn't on { $machine }.
automations-page-signed-out = { $machine } isn't signed in to { $tracker }.
automations-page-signed-out-command = { $machine } isn't signed in to { $tracker }. Run this on { $machine }:
automations-page-connect = Connect { $tracker }
automations-page-cli-missing = { $cli } isn't installed on { $machine }.
automations-page-install-cli = Install { $cli }
automations-page-no-source = No issues to take: nothing is linked.
automations-page-link-issues = Link issues
automations-page-unknown-marker = No status or label is called { $marker }.
automations-page-failed = Failed { $ago } ago.
automations-page-failed-exit = Failed { $ago } ago: exit { $code }.
automations-page-failed-reason = Failed { $ago } ago: { $reason }
automations-page-running = Running for { $span }.
automations-page-started = { $ago } ago: started { $count }
automations-page-none-ready = { $ago } ago: no issue was ready
automations-page-checked = { $ago } ago: checked for archive
automations-page-next = Next in { $span }
automations-page-edit = Edit…
automations-page-show-run = Show run
automations-page-runs = Runs…
automations-page-took = Took { $span }
automations-page-remove-body = This removes it from { $workspace }'s settings.toml. It runs until that branch is merged.
automations-page-remove-body-new = This removes it from settings.toml in a new Workspace. It runs until that branch is merged.
automations-page-form-command-title = Add a scheduled command
automations-page-form-command = Command
automations-page-form-timeout = Stops after
automations-page-form-save-in = Save in
automations-page-form-new-workspace = New Workspace
automations-page-form-next = Next: commit and merge that branch, then turn it on here.
automations-page-form-next-in = Next: commit and merge { $workspace }, then turn it on here.
automations-page-form-again = Next: commit and merge that branch, then turn it on here again. It stays off until you do.
automations-page-form-again-in = Next: commit and merge { $workspace }, then turn it on here again. It stays off until you do.
automations-page-problem-command = Write a command.
automations-page-problem-timeout = Write a whole number and s, m or h, such as 1h.
automations-page-busy = A Workspace of this repository is being made. Try again in a moment.
# In Edit, when the merged block changed under the dialog.
automations-page-form-base-changed = { $name } changed on the base branch after you opened this. Nothing was saved. Save again to replace it with your version.
# In Edit, when the Workspace saved in holds neither the merged block nor the one shown.
automations-page-form-other-block = { $workspace } has another version of { $name }. Nothing was saved. Save in New Workspace instead.
# After Remove or Keep, when its Workspace went meanwhile.
automations-page-target-gone = { $workspace } was archived or removed, so nothing was changed.
automations-page-at-once = Issues at once
automations-page-at-once-line = How many issues of one repository a Machine works on.
automations-page-repositories = Repositories
automations-page-cant-run = Can't run: { $cause }
automations-page-failing = Failing
automations-page-at-work = { $count } at work
automations-page-turned-off = Turned off
automations-page-idle = Idle
automations-page-missing = { $machines } can't be reached. Repositories that are only there are missing.
automations-page-none = No repository has automations yet.
automations-page-none-hint = Add one in a repository's Automations page.
automations-page-runs-title = Runs of { $name }
automations-page-runs-reading = Reading the runs…
automations-page-runs-kept = The last 50 runs are kept.
automations-page-runs-log = Show log
automations-page-today = Today
automations-page-yesterday = Yesterday
automations-page-runs-span = { $from } to { $to }
automations-page-runs-empty =
    { $count ->
        [one] { $count } run, no issue was ready
       *[other] { $count } runs, no issue was ready
    }
automations-page-runs-started = Started { $count }
automations-page-runs-left-out = { $count ->
        [one] { $count } issue skipped
       *[other] { $count } issues skipped
    }
automations-page-runs-ended = { $outcome }: { $reason }
# Under Issues from: linked teams or projects the repository's settings file names. $names is a list of them, $tracker Linear or Kaneo.
automations-page-source-file = { $names } · { $tracker } · from `settings.toml`
# The same for the ones the user picked in Repository → Issues.
automations-page-source-own = { $names } · { $tracker } · your own list
# A row's status while the card above, titled Runs on, says what the user has to do before anything starts.
automations-page-stopped = Stopped: see Runs on.
# A repository's line on You → Automations when only its own page has the room to say why.
automations-page-cant-run-see = Can't run: open it to see why
# Over a pickup's latest result when another source still works.
automations-page-signed-out-skipped = { $machine } isn't signed in to { $tracker }, so its issues are skipped.
# The same with the command that signs in under it.
automations-page-signed-out-skipped-command = { $machine } isn't signed in to { $tracker }, so its issues are skipped. Run this on { $machine }:
# The same when the program that reads the issues is missing. $cli is gh or glab, $tracker GitHub or GitLab.
automations-page-cli-missing-skipped = { $cli } isn't installed on { $machine }, so { $tracker } issues are skipped.
# Under the title Repositories on You → Automations.
automations-page-repositories-line = Open one to change where its automations run.
# The empty overview's button. $repository is the selected repository.
automations-page-open-automations-of = Open { $repository }'s Automations
# Under a prompt or command cut to three lines: shows the whole of it.
automations-page-show-all = Show all
automations-page-show-less = Show less
# The latest run took $count issues and the agents of only $started of them started.
automations-page-started-of = { $ago } ago: started { $started } of { $count }
automations-page-runs-started-of = Started { $started } of { $count }
# Why a repository can't run, on You → Automations and in a notification. $repository is another repository, $machine its Machine.
automations-page-shares-issues = It takes the same issues as { $repository }, which runs on { $machine }.
# Under the title of a pickup's dialog. $sources lists the linked teams and projects and the repository, such as Website relaunch · Linear, github.com/acme/website.
automations-page-form-issues-from = Issues from { $sources }
# The same when nothing is linked, beside the button Link issues.
automations-page-form-no-source = No issues are linked yet.
