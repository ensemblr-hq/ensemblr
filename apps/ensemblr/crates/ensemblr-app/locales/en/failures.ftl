## What each daemon failure code says to the user, in a toast or beside the
## control that failed. One message per code.

# What a code a group doesn't expect says; it never shows while the codes are sorted right.
failures-any = Ensemblr's daemon refused that.

# Toast: the connection to Ensemblr's own daemon dropped.
failures-lost-daemon = Ensemblr lost its daemon. It's reconnecting; try again in a moment.
# Toast: a request to another computer could not be routed. "Its entry in the sidebar" is that computer's row.
failures-unroutable = Ensemblr couldn't reach that computer. Its entry in the sidebar says why.
# Toast: the running daemon's version differs from the app's.
failures-incompatible = The daemon running is another version. Quit Ensemblr and stop the daemon so the matching one starts.
# Toast: an agent's process started Ensemblr, which turns it away from the daemon's socket.
failures-agent-process = An agent started Ensemblr, and agents reach Ensemblr through its control tools, not its socket.
# Toast: the daemon could not be started.
failures-daemon-start = Ensemblr couldn't start its daemon. Its log says why.

# Toast: the Harness refused a request.
failures-refused = The Harness refused the request.
failures-command-unavailable = The Harness didn’t load Ensemblr’s { $command } in this Session, so the message wasn’t sent.
# Toast: a background run's output was cleaned up.
failures-background-run-gone = This run’s output is no longer available.
# Toast: clearing a Goal needs the turn to stop first, and it did not in time.
failures-goal-clear-timed-out = The interrupted turn didn’t finish in time to clear the goal.

# Toast: why a read of a file on another computer was refused.
failures-blob-not-found = That file isn't there any more.
failures-blob-outside-reach = Ensemblr can't open that file.
failures-blob-changed = That file changed while it was being read. Try again.
failures-blob-too-large = That file is too large to open here.

# Toast: why an upload to another computer was refused. $max is the limit in megabytes.
failures-upload-too-large = That file is larger than the { $max } MB an attachment can hold.
failures-upload-unknown = That upload is gone. Attach the file again.
failures-upload-garbled = The file didn't arrive intact. Try attaching it again.
failures-upload-disk = The other computer couldn't save the file.

# Toast: why a folder on another computer couldn't be listed.
failures-folder-not-found = That folder isn't there.
failures-folder-not-a-folder = That isn't a folder.
failures-folder-denied = Ensemblr can't read that folder.

# Why the one-time move from Ensemblr 0.2 was refused.
failures-cutover-wrong-channel = Only an installed copy of Ensemblr can do this.
failures-cutover-legacy-running = Quit Ensemblr 0.2, then check again.
failures-cutover-stale-plan = The Ensemblr 0.2 files changed after review. Check them again before applying.
failures-cutover-unsafe-source = The Ensemblr 0.2 folder has an unsafe path. Choose another folder.
failures-cutover-scan = Ensemblr couldn't check the 0.2 installation. Its daemon log says why.
failures-cutover-apply = Ensemblr couldn't finish adding items. The 0.2 files remain in place. The daemon log has more information.

# Toast: a request the daemon couldn't take.
failures-request-invalid = Ensemblr's daemon didn't take that request. Update the app and the daemon together.
failures-internal = Something went wrong in the daemon. Its log says what.
failures-unknown-project = That Project is no longer there.
failures-unknown-workspace = That Workspace is no longer there.
failures-workspace-busy = That Workspace is busy with something else. Try again when it's done.
failures-no-live-workspace = That Workspace has no worktree.
failures-already-archived = That Workspace is archived already.
failures-not-archived = That Workspace isn't archived.
failures-not-merged = That Workspace's pull or merge request hasn't merged, so there's nothing to continue from.
# Toast: $files names up to three files, then how many more.
failures-uncommitted-overwrite = Continuing would overwrite uncommitted changes to { $files }. Commit or discard them, then continue again.
failures-capture-failed = The Workspace's work couldn't be kept, so nothing was removed.
failures-project-has-locked-workspaces = { $count ->
    [one] Unlock the Project’s archived Workspace before removing the Project.
   *[other] Unlock the Project’s { $count } archived Workspaces before removing the Project.
    }
failures-workspace-locked = This archived Workspace is locked.
failures-project-has-workspaces = { $count ->
    [one] The Project still has { $count } live Workspace.
   *[other] The Project still has { $count } live Workspaces.
}

# Part of a sentence naming changed files, when none are known.
failures-files-none = some files
# Two or three files: $first is the comma-joined leading files, $last the final one.
failures-files-and = { $first } and { $last }
# More files than are named: $shown is the comma-joined files, $rest how many more.
failures-files-more = { $shown } and { $rest } more

# Toast: a place on disk that doesn't suit. $path is a path.
failures-not-a-repository = { $path } isn't a git repository.
failures-not-repository-root = Open the checkout's root instead: { $root }.
failures-path-exists = { $path } exists already.
failures-settings-unparseable = { $path } doesn't parse.
failures-forbidden-place = { $path } belongs to Ensemblr 0.2 or Concierge.

# Toast: git, GitHub, branches and names.
# $forge is the forge whose CLI failed: github, gitlab or other.
failures-forge-cli-unavailable = { $forge ->
    [gitlab] The GitLab CLI, glab, isn't installed or isn't signed in.
   *[other] The GitHub CLI, gh, isn't installed or isn't signed in.
}
# $forge is the forge whose CLI failed: github, gitlab or other.
failures-forge-cli-failed = { $forge ->
    [gitlab] The GitLab CLI failed. Run glab auth status to see why.
   *[other] The GitHub CLI failed. Run gh auth status to see why.
}
failures-git-failed = git failed. The daemon's log has its output.
failures-branch-not-found = There's no branch { $branch }.
failures-branch-checked-out-workspace = { $branch } is checked out in another Workspace.
failures-branch-checked-out-root = { $branch } is checked out in the Project's own folder. Switch that folder to another branch, or start a new branch from it.
failures-branch-checked-out-elsewhere = { $branch } is checked out at { $path }. Switch that folder to another branch or remove the worktree, or start a new branch from it.
failures-branch-exists = A branch { $branch } exists already.
failures-branch-pinned = { $branch } wasn't made by this Workspace, so it keeps its name.
failures-invalid-branch-name = { $branch } isn't a valid branch name.
failures-base-branch-missing = The Project has no base branch to start from.
failures-pull-request-not-found = There's no pull or merge request #{ $number }.
failures-fork-asks = This request comes from a repository that isn't yours. Ensemblr asks before running its code.
failures-issue-not-found = There's no issue #{ $number }.
failures-issue-not-open = Issue #{ $number } is no longer open and unassigned in this repository.
failures-not-nameable = You named that Workspace, so agents leave its name alone.

# Toast: why a name was refused.
failures-name-empty = A name can't be empty.
failures-name-too-long = That name is too long: 64 characters at most.
failures-name-leading-dot = A name can't start with a dot.
failures-name-disallowed = Use letters, digits, spaces, dots, dashes and underscores in a name.

# Toast: agents and their chats.
failures-chat-closed = That chat is closed.
# $model is a model name.
failures-unknown-model = No agent runs the model { $model }.
# $harness is a Harness's name.
failures-harness-unavailable = { $harness } isn't available.
failures-chat-not-running = That chat isn't running.
failures-model-on-other-harness = { $model } runs on { $harness }.
failures-branch-unsupported = { $harness } can't branch a chat.
failures-branch-point-missing = There's no prompt there to branch at.
failures-harness-timed-out = { $harness } didn't answer in time. Try again.
failures-no-reset-waiting = That rate limit has no known reset to wait for.
failures-update-in-progress = Ensemblr is installing an update. Try sending again in a moment.
failures-turn-running = Wait for the agent to finish its turn.
failures-unknown-prompt = That question was answered already.
failures-invalid-reply = Those answers don't fit the questions.

# The composer's strip when a Harness refused a change to a Session setting, with the value asked for.
failures-change-refused-value = { $harness } didn't take the { $setting ->
    [model] model
   *[thinking] Thinking level
} { $value }.
# The same, when the value isn't known.
failures-change-refused = { $harness } didn't take that { $setting ->
    [model] model
   *[thinking] Thinking level
} change.

# Toast: a change was asked of a Workspace that a Move holds.
failures-move-moving = This Workspace is being moved.
# Beside a control: a Move refused a request.
failures-move-refused = The Workspace couldn't be moved.
# Fleet pane: a request needs a Fleet and this computer has joined none.
failures-fleet-not-joined = This computer isn't in a Fleet.
# Fleet pane: the keyring can't hold this computer's key.
failures-fleet-keyring = This computer's keyring can't keep its Fleet key.
# Fleet pane: the member asked about is not in the list.
failures-fleet-unknown-member = The Fleet has no such member.
