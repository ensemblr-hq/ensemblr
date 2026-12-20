## Builder A's words (phase 11): the Plan and AFK toggles and their tooltips, the review bar, the Plan card, and the compute queue's panel.

# The Plan Mode toggle.
agent-modes-plan = Plan Mode
# The AFK toggle.
agent-modes-afk = AFK
# What Plan Mode does, in the toggle's tooltip (Ensemblr 0.2 ADR 0060: name the behaviour).
agent-modes-plan-does = Reads and plans. Nothing is written until you approve.
# What AFK does.
agent-modes-afk-does = Works without asking you. Opens a pull or merge request, never merges.
# The review bar while a plan waits.
agent-modes-plan-ready-titled = Plan ready for review · { $title }
# Why the draft can't be sent while a plan waits, and what happens to it.
agent-modes-locked = Sending waits for your decision. What you write goes with Approve.
# The review bar while the user refines the plan.
agent-modes-refining = Refining the plan; send your changes
# Opens the plan.
agent-modes-open-plan = Open plan
# Open plan's tooltip.
agent-modes-open-plan-does = Show the whole plan
# Approves the plan.
agent-modes-approve = Approve
# Approve's tooltip.
agent-modes-approve-does = Plan Mode goes off and the agent implements the plan
# Asks for changes.
agent-modes-refine = Refine
# Refine's tooltip.
agent-modes-refine-does = Write what to change; the agent revises the whole plan
# Hands the plan to a new chat.
agent-modes-hand-off = Hand off
# Hand off's tooltip.
agent-modes-hand-off-does = A new chat in this Workspace implements the plan
# Hand off on this chat's model.
agent-modes-same-model = Same Model
# The Plan card's revision.
agent-modes-revision = Revision { $revision }
# Under a cut plan.
agent-modes-show-more = Show more
# Under an opened plan.
agent-modes-show-less = Show less
# The timeline's line for a decision on the plan. Case: approved.
agent-modes-decided-approved = You approved the plan
# The timeline's line for a decision on the plan. Case: refining.
agent-modes-decided-refining = You asked for changes to the plan
# The timeline's line for a decision on the plan. Case: handed-off.
agent-modes-decided-handed-off = You handed the plan to a new chat
# The timeline's line for a decision on the plan. Case: dismissed.
agent-modes-decided-dismissed = Plan Mode went off; the plan was set aside
# The compute queue's panel.
agent-modes-queue = Compute queue
# The panel's count badge, as the screen reader says it.
agent-modes-jobs = { $count ->
        [one] { $count } job
       *[other] { $count } jobs
    }
# A job that waits for a slot.
agent-modes-queued = Queued #{ $position }
# Runs a queued job now, past the slots.
agent-modes-start-now = Start now
# Cancels a job.
agent-modes-cancel = Cancel
# Opens a job's log.
agent-modes-open-log = Open log
# A job's Workspace, `place`, on the Machine `machine` whose queue it is in, while the app has several Environments.
agent-modes-on-machine = { $place } · { $machine }
# Show Compute Queue with nothing in it.
agent-modes-queue-empty = Nothing is in the Compute queue.
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-workspace = It's { $path } in its Workspace.
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-place = It's { $path } in { $place }.

# A mode toggle's tooltip while the mode is on: its name, then what it does.
agent-modes-toggle-tip-on = { $name }: on. { $does }
# A mode toggle's tooltip while the mode is off: its name, then what it does.
agent-modes-toggle-tip-off = { $name }: off. { $does }

# The review bar while a plan waits and has no title.
agent-modes-plan-ready-untitled = Plan ready for review

# The job card the compute queue's rows open on hover.
# The job card's label for who queued the job.
agent-modes-card-queued-by = Queued by
# Who queued a job the user put in the queue themselves.
agent-modes-card-you = You
# The job card's label for when the job was queued.
agent-modes-card-queued = Queued
# The job card's label for the job's Workspace.
agent-modes-card-workspace = Workspace
# Who queued a job an automation started, in the job card's Queued by row.
agent-modes-card-automation = Automation
# The job card's label for what an automation's job belongs to, which is no Workspace.
agent-modes-card-belongs-to = Belongs to
# The job card's label for where the job runs: a Child worktree and a folder in it.
agent-modes-card-runs-in = Runs in
# The job card's label for the job's log file.
agent-modes-card-log = Log
# The job card's label for the latest earlier run of the command.
agent-modes-card-last-run = Last run
# The job card's label for what the job's processes use.
agent-modes-card-usage = Usage
# When a job that runs was queued, `time`, and how long it waited for a slot, `waited`.
agent-modes-card-queued-waited = { $time } · waited { $waited }
# The folder `folder` a job runs in, inside the Child worktree `worktree`.
agent-modes-card-runs-in-both = { $worktree } › { $folder }
# The latest earlier run exited with 0 after `duration`, `ago` ago.
agent-modes-card-last-passed = Passed in { $duration } · { $ago }
# The latest earlier run exited with the code `code` after `duration`, `ago` ago.
agent-modes-card-last-failed = Failed after { $duration } (exit { $code }) · { $ago }
# The latest earlier run was ended by a signal after `duration`, `ago` ago.
agent-modes-card-last-signal = Stopped by a signal after { $duration } · { $ago }
# The latest earlier run was cancelled after `duration`, `ago` ago.
agent-modes-card-last-cancelled = Cancelled after { $duration } · { $ago }
# What a job's processes use: CPU, `cpu`, resident memory, `memory`, and how many processes there are.
agent-modes-card-usage-cpu = { $cpu } CPU · { $memory } · { $processes ->
        [one] 1 process
       *[other] { $processes } processes
    }
# What a job's processes use before a CPU reading exists: resident memory, `memory`, and how many processes there are.
agent-modes-card-usage-idle = { $memory } · { $processes ->
        [one] 1 process
       *[other] { $processes } processes
    }
# A CPU share in whole percent of one core.
agent-modes-card-percent = { $percent }%
# The job card's status line for a running job: how long it has run, `elapsed`, of the typical duration, `typical`.
agent-modes-card-status-progress = { $elapsed } of { $typical }
# The job card's status line for a running job past the typical duration: how long it has run, `elapsed`, the typical duration, `typical`, and by how much it is over, `over`.
agent-modes-card-status-over = { $elapsed } of { $typical } · { $over } over
# The job card's status line for a queued job: its place in line, `position`, from 1, and how long it has waited, `waited`.
agent-modes-card-status-queued = #{ $position } in line · waiting { $waited }
# The job card's status line for a running job with no earlier run to measure against: how long it has run, `elapsed`.
agent-modes-card-status-running = Running for { $elapsed }
# The job card's status line for a queued job whose command ran before: place in line `position`, wait `waited`, and the typical duration `typical`.
agent-modes-card-status-queued-usually = #{ $position } in line · waiting { $waited } · usually { $typical }
# The job card's history line when the command never ran before.
agent-modes-card-no-history = No earlier runs
