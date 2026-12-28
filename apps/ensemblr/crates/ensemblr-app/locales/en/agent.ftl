## Phase 11's words (ADR 0115): the commands' labels and what each `agent` failure code says, the lead's; Builder A's words for the toggles, the review bar, the Plan card and the queue's panel are in `modes`, Builder C's for chips, the linked row, the checkpoint picker and the restore dialog in `files`.

# What a phase 11 command is called in every menu. Case: toggle-plan-mode.
agent-label-toggle-plan-mode = Plan Mode
# What a phase 11 command is called in every menu. Case: toggle-afk-mode.
agent-label-toggle-afk-mode = AFK
# What a phase 11 command is called in every menu. Case: approve-plan.
agent-label-approve-plan = Approve Plan
# What a phase 11 command is called in every menu. Case: refine-plan.
agent-label-refine-plan = Refine Plan
# What a phase 11 command is called in every menu. Case: hand-off-plan.
agent-label-hand-off-plan = Hand Off Plan…
# What a phase 11 command is called in every menu. Case: open-plan.
agent-label-open-plan = Open Plan
# What a phase 11 command is called in every menu. Case: restore-checkpoint.
agent-label-restore-checkpoint = Restore Checkpoint…
# What a phase 11 command is called in every menu. Case: attach-folder.
agent-label-attach-folder = Attach Folder…
# What a phase 11 command is called in every menu. Case: link-directory.
agent-label-link-directory = Link Directory…
# What a phase 11 command is called in every menu. Case: show-compute-queue.
agent-label-show-compute-queue = Show Compute Queue
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-review-pending.
agent-failure-plan-tool-disconnected = Plan Mode is unavailable because the Harness is not connected to Ensemblr’s plan tool. Reconnect it and try again.
agent-failure-plan-review-pending = A plan is waiting for your review. Approve, refine or hand it off first.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: not-planning.
agent-failure-not-planning = This chat isn't in Plan Mode.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: no-pending-plan.
agent-failure-no-pending-plan = No plan is waiting for review.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-plan-too-long = The plan is too long: { $limit } characters at most.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-write-failed.
agent-failure-plan-write-failed = The plan couldn't be saved. The last version is kept.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-not-found.
agent-failure-checkpoint-not-found = That checkpoint is gone: it was pruned or never taken.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-turns-running = { $running ->
        [one] { $running } agent is working in this Workspace. Wait for it to finish, or stop it.
       *[other] { $running } agents are working in this Workspace. Wait for them to finish, or stop them.
    }
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-failed.
agent-failure-checkpoint-failed = The checkpoint couldn't be read or restored.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-linked-directory-not-absolute = { $path } can't be linked: it isn't a full path.
# A directory the user tried to link: nothing exists at the path.
agent-failure-linked-directory-missing = { $path } can't be linked: nothing is there.
# A directory the user tried to link: the path is a file.
agent-failure-linked-directory-not-directory = { $path } can't be linked: it isn't a folder.
# A directory the user tried to link: the path is the filesystem root.
agent-failure-linked-directory-root = { $path } can't be linked: it's the whole disk.
# A directory the user tried to link: it is inside the Workspace the agent already reads.
agent-failure-linked-directory-inside-workspace = { $path } can't be linked: it's inside this Workspace, which the agent reads already.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-too-many-linked-directories = A chat can link { $limit } directories at most.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: unknown-job.
agent-failure-unknown-job = That job has already left the queue.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-connector-locked = { $server } can't be set in this Session.
