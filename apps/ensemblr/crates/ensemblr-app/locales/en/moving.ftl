## Words for moving a Workspace to another Environment (phase 19, part C4): the dialog, the progress on a row or card, History's moved-away row, the banner of a Move that waits, and what each refusal says.

# The menu's and palette's label.
moving-move-to = Move to…
# The dialog's title.
moving-title = Move { $workspace }
# What a Move does, under the title.
moving-body = Files, unpushed commits and Sessions go with it. This copy is archived here once they arrive.
# Above the list of Environments.
moving-move-target = Move to
# A greyed row's second line.
moving-unreachable = Can't be reached right now
# While the check runs.
moving-checking = Asking { $machine } and this computer what can move…
# The check itself failed.
moving-check-failed = Couldn't check this Workspace.
# What closes, and what is deleted here.
moving-stays = Open terminals close. Files git ignores don't move and are deleted on this computer, except .context, which moves, and those that Files to copy covers, which the archive here keeps.
# The confirm button.
moving-confirm = Move to { $machine }
# The confirm button before a target is checked.
moving-confirm-plain = Move
# Over a list of what is running.
moving-busy-title = Wait for these to finish first:
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-turn = A turn runs in { $session }.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-queued = { $count ->
        [one] { $count } message waits in { $session }.
       *[other] { $count } messages wait in { $session }.
    }
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-run-script = The { $name } script is running.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it. Case: setup.
moving-busy-setup = The Setup script is running.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-job = { $label } is waiting in the Compute queue.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-signed-in = { $name } isn't signed in on { $machine }, so its Sessions can't continue there yet.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-installed = { $name } isn't installed on { $machine }, so its Sessions can't continue there yet.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-no-models = { $name } has no model you can use on { $machine }, so its Sessions can't continue there yet.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-unsupported = { $name } doesn't run on { $machine }, so its Sessions can't continue there yet.
# How much moves.
moving-size = About { $size } moves.
# The Move is over what one carries, and what is largest.
moving-too-large-part = { $name } ({ $size })
# The Move is over what one carries, and what is largest.
moving-too-large = This Workspace is { $size }, over the { $limit } a Move carries.
# The Move is over what one carries, and what is largest.
moving-too-large-parts = This Workspace is { $size }, over the { $limit } a Move carries. Largest: { $parts }. Clean those up and try again.
# The Project has no remote.
moving-no-remote = This Project has no remote, so it can't be cloned on { $machine }.
# A Move's step, on a row or card, after "Moving to {machine}".
moving-checking-step = Checking
# Cloning the Project there.
moving-cloning-step = Cloning the Project
# Writing the package.
moving-packing-step = Packing
# Unpacking on the target.
moving-unpacking-step = Unpacking
# The commit point.
moving-finishing-step = Archiving here
# The last step.
moving-committing-step = Going live
# Sending, with a percentage.
moving-sending-step = Sending { $percent }%
# A row's and card's progress line.
moving-moving-to = Moving to { $machine } · { $step }
# A sidebar row's shorter line: the step is in its tooltip.
moving-moving-short = Moving to { $machine }…
# The Cancel icon's tooltip.
moving-cancel-tip = Cancel the Move
# History's line on the copy a Move left.
moving-moved-to = Moved to { $machine }
# What Restore asks of a moved-away copy.
moving-restore-ask = { $workspace } lives on { $machine } now. Restore this copy too?
# The question's confirm button.
moving-restore-anyway = Restore this copy
# A Move that archived here and waits for the target.
moving-waiting = Waiting for { $machine } to finish the Move
# The banner's button.
moving-retry = Retry
# History's short line for a Move that waits on its target; the machine is in its tip.
moving-waiting-short = Move waiting
# A finished arrival's toast.
moving-finished = { $workspace } finished moving to { $machine }
# A Move that came through.
moving-moved = { $workspace } moved to { $machine }
# A Move the user cancelled.
moving-cancelled = Stopped moving { $workspace }. It is still here, as it was.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-moving = { $workspace } is already being moved.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-not-live = { $workspace } isn't live, so it can't move.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-same-environment = { $workspace } is on { $machine } already.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-disk-full = { $machine } needs { $needed } free for this Move and has { $free }.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-already-here = { $workspace } is already live on { $machine }.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-diverged = { $branch } on { $machine } has commits this Workspace doesn't. Nothing moved.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-checked-out = { $branch } is checked out at { $display } on { $machine }. Nothing moved.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-base-missing = { $machine } couldn't fetch a commit this Workspace builds on. Nothing moved. Check that { $machine } can reach the Project's remote and that the commit is still on it, then try again.
# What a refusal says, for the dialog's alert and the failure toast. Case: expired.
moving-refused-expired = The Move took too long and was given up. Nothing moved.
# What a refusal says, for the dialog's alert and the failure toast. Case: hash-mismatch.
moving-refused-hash-mismatch = The files changed in transit. Nothing moved; try again.
# What a refusal says, for the dialog's alert and the failure toast. Case: out-of-order-unknown-committed.
moving-refused-out-of-order-unknown-committed = The two computers disagreed about the Move. Nothing moved; try again.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-names-collide = { $machine } treats { $first } and { $second } as the same file. Nothing moved. Rename one of them, then try again.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-has-child-worktrees = { $workspace } has child worktrees. Merge them back or discard them, then move it.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-failed = The Move failed: { $reason }. Nothing moved.

# What a busy Workspace names when the Session has no name: used in the lines that say where a turn runs or messages wait.
moving-busy-a-session = a Session

# What a Move's check says for a destination whose name isn't known yet, inside a sentence.
moving-the-target = the target
