## Builder A's words (phase 11): the Plan and AFK toggles and their tooltips, the review bar, the Plan card, and the compute queue's panel.

# The Plan Mode toggle.
agent-modes-plan = Plan Mode
# The AFK toggle.
agent-modes-afk = AFK
# What Plan Mode does, in the toggle's tooltip (Ensemblr 0.2 ADR 0060: name the behaviour).
agent-modes-plan-does = Reads and plans. Nothing is written until you approve.
# What AFK does.
agent-modes-afk-does = Works without asking you. Opens a pull request, never merges.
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

# A job that runs, with the time it has run as hours:minutes:seconds or minutes:seconds.
agent-modes-running = Running { $time }
