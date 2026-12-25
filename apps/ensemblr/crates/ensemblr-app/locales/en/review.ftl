## Phase 10's words (Builder C): its commands' labels, its submenus, why a.

# File's submenu of pull request actions.
review-menu-pull-request = Pull or Merge Request

# File's submenu of Changes actions.
review-menu-changes = Changes

# Mark Viewed's item on a file already viewed.
review-mark-not-viewed = Mark Not Viewed

# Keep Preview Tab Open's item in a row's menu, which opens that row.
review-keep-open = Keep Open

# The command that signs GitHub's CLI in, shown in the command chip wherever
# gh isn't signed in.
review-gh-sign-in = gh auth login

# The command that signs GitLab's CLI in to a host, shown in the command chip
# wherever glab isn't signed in. $host is the GitLab host, such as gitlab.com.
review-glab-sign-in = glab auth login --hostname { $host }

# The command that signs GitLab's CLI in when the host isn't known.
review-glab-sign-in-any = glab auth login

# The menu item that runs the search files command.
review-label-search-files = Go to File…

# The menu item that runs the keep preview tab open command.
review-label-keep-preview-tab-open = Keep Preview Tab Open

# The menu item that runs the push branch command.
review-label-push-branch = Push Branch

# The menu item that runs the commit and push command.
review-label-commit-and-push = Commit and Push

# The menu item that runs the create or update pr command.
review-label-create-or-update-pr = Create or Update Pull or Merge Request…

# The menu item that runs the create draft pr command.
review-label-create-draft-pr = Create Draft Pull or Merge Request…

# The menu item that runs the create pr manually command. It is in the app's
# menus, where no Project is chosen, so it names no forge.
review-label-create-pr-manually = Create Pull or Merge Request on Forge

# The menu item that runs the mark pr ready command.
review-label-mark-pr-ready = Mark Ready for Review

# The menu item that runs the merge pr command.
review-label-merge-pr = Merge…

# The menu item that runs the resolve conflicts command.
review-label-resolve-conflicts = Resolve Conflicts

# The menu item that runs the fix errors command.
review-label-fix-errors = Fix Failing Checks

# The menu item that runs the review changes command.
review-label-review-changes = Review Changes

# The menu item that runs the refresh checks command.
review-label-refresh-checks = Refresh Checks

# The menu item that runs the discard all uncommitted command.
review-label-discard-all-uncommitted = Discard All Uncommitted Changes…

# The menu item that runs the add all comments to chat command.
review-label-add-all-comments-to-chat = Add All Comments to Chat

# The menu item that runs the show agents command.
review-label-show-agents = Agents

# The menu item that runs the show all files command.
review-label-show-all-files = All Files

# The menu item that runs the show changes command.
review-label-show-changes = Changes

# The menu item that runs the show checks command.
review-label-show-checks = Checks

# The menu item that runs the show uncommitted command.
review-label-show-uncommitted = Uncommitted Changes

# The menu item that runs the toggle split command.
review-label-toggle-split = Split Diff

# The menu item that runs the toggle wrap command.
review-label-toggle-wrap = Wrap Lines

# The menu item that runs the toggle hidden chars command.
review-label-toggle-hidden-chars = Show Hidden Characters

# The menu item that runs the toggle file mode command.
review-label-toggle-file-mode = Show Whole File

# The menu item that runs the toggle markdown source command.
review-label-toggle-markdown-source = Show Markdown Source

# The menu item that runs the toggle viewed command.
review-label-toggle-viewed = Mark Viewed

# The menu item that runs the next change command.
review-label-next-change = Next Change

# The menu item that runs the previous change command.
review-label-previous-change = Previous Change
review-label-next-file = Next Changed File
review-label-previous-file = Previous Changed File

# The menu item that runs the add comment command.
review-label-add-comment = Add Comment

# The menu item that runs the submit comment command.
review-label-submit-comment = Post Comment

# The menu item that runs the open diff command.
review-label-open-diff = Open Diff

# The menu item that runs the open file command.
review-label-open-file = Open File

# The menu item that runs the attach to chat command.
review-label-attach-to-chat = Attach to Chat

# The menu item that runs the attach diff to chat command.
review-label-attach-diff-to-chat = Attach Diff to Chat

# The menu item that runs the discard file command.
review-label-discard-file = Discard Changes…

# The menu item that runs the copy path command.
review-label-copy-path = Copy Path

# The menu item that runs the add comment to chat command.
review-label-add-comment-to-chat = Add to Chat

# The menu item that runs the resolve comment command.
review-label-resolve-comment = Resolve

# The menu item that runs the reply to comment command.
review-label-reply-to-comment = Reply

# The menu item that runs the delete comment command.
review-label-delete-comment = Delete Comment

# The menu item that runs the open on forge command. It is in the app's menus,
# where no Project is chosen, so it names no forge.
review-label-open-on-forge = Open on Forge

# Why a review command is disabled: the branch has no pull request.
review-reason-no-pull-request = This branch has no pull or merge request yet.

# Why a review command is disabled: the branch already has an open pull request.
review-reason-pull-request-open = The branch has an open pull or merge request already.

# Why a review command is disabled: the pull request isn't a draft.
review-reason-not-draft = The pull or merge request isn't a draft.

# Why a review command is disabled: the pull request is a draft.
review-reason-draft = The pull or merge request is a draft. Mark it ready first.

# Why a review command is disabled: the pull request is merged or closed.
review-reason-not-open = The pull or merge request is merged or closed.

# Why a review command is disabled: no check is failing.
review-reason-no-failing-checks = No check is failing.

# Why a review command is disabled: the Workspace has no changes.
review-reason-no-changes = This Workspace has no changes.

# A file's size under 1 KB. $value is the number of bytes.
review-size-bytes = { $value } B

# A file's size in kilobytes. $value is a number with one decimal.
review-size-kilobytes = { $value } KB

# A file's size in megabytes. $value is a number with one decimal.
review-size-megabytes = { $value } MB

# How long ago something happened: under a minute.
review-ago-just-now = just now

# How long ago something happened, in minutes. Keep it short.
review-ago-minutes = { $count } min ago

# How long ago something happened, in hours. Keep it short.
review-ago-hours = { $count } h ago

# How long ago something happened: between one and two days.
review-ago-yesterday = yesterday

# How long ago something happened, in days.
review-ago-days = { $count ->
    [one] { $count } day ago
   *[other] { $count } days ago
}

# A toast: a path was refused. $why is the reason, one of the review-path-* messages.
review-failure-invalid-path = That path won't do: { $why }.

# A toast: the path is not a file. $path is the path.
review-failure-not-a-file = { $path } isn't a file.

# A toast: the path is not a folder. $path is the path.
review-failure-not-a-directory = { $path } isn't a folder.

# A toast: a file couldn't be read. $path is the path.
review-failure-file-unreadable = Ensemblr couldn't read { $path }.

# A toast: the file changed under the open view.
review-failure-text-gone = That file changed. Open it again.

# A toast: the commit isn't on this branch.
review-failure-unknown-commit = That commit isn't on this branch.

# A toast: the comment no longer exists.
review-failure-unknown-comment = That comment is gone.

# A toast: the todo no longer exists.
review-failure-unknown-todo = That todo is gone.

# A toast: a comment with no text was submitted.
review-failure-empty-body = Write something first.

# A toast: a comment is too long. $max is the limit in characters.
review-failure-body-too-long = Keep it under { $max } characters.

# A toast: too many comments at once. $max is the limit.
review-failure-too-many-comments = Add at most { $max } comments at once.

# A toast: a comment's line is no longer in the file.
review-failure-line-out-of-range = That line isn't in the file any more.

# A toast: the files changed between the preview and the discard.
review-failure-discard-stale = The files changed since you looked. Check what will be discarded again.

# A toast: the remote is on neither GitHub nor GitLab.
review-failure-not-github = Ensemblr cannot identify this remote. Use a remote with a recognized host, or set gh’s default to this repository.

# A notice: the forge's CLI isn't signed in. A command to run sits beside it. $forge is github (gh) or gitlab (glab); $host is the GitLab host, empty on GitHub.
review-failure-gh-not-authenticated = { $forge ->
    [gitlab] GitLab's CLI isn't signed in to { $host }. Run this in a terminal, then try again.
   *[other] GitHub's CLI isn't signed in. Run this in a terminal, then try again.
}

# A toast: the forge is limiting requests. $forge is github or gitlab.
review-failure-gh-rate-limited = { $forge ->
    [gitlab] GitLab is limiting requests. Ensemblr will try again shortly.
   *[other] GitHub is limiting requests. Ensemblr will try again shortly.
}

# A toast: the branch has no pull request. $forge is github, gitlab or other.
review-failure-no-pull-request = { $forge ->
    [gitlab] This branch has no merge request yet.
   *[other] This branch has no pull request yet.
}

# A toast: the pull request is a draft. $forge is github, gitlab or other.
review-failure-pull-request-is-draft = { $forge ->
    [gitlab] The merge request is a draft. Mark it ready first.
   *[other] The pull request is a draft. Mark it ready first.
}

# A toast: the pull request isn't open. $forge is github, gitlab or other.
review-failure-pull-request-not-open = { $forge ->
    [gitlab] The merge request isn't open.
   *[other] The pull request isn't open.
}

# A toast: new commits arrived after the merge summary was made.
review-failure-head-moved = New commits arrived since the summary, so nothing was merged. Look again.

# A toast: checks are failing or still running. $forge is github, gitlab or other: GitLab has no way to merge anyway.
review-failure-checks-block-merge = { $forge ->
    [gitlab] Checks are failing or still running.
   *[other] Checks are failing or still running. Merge anyway only if you mean to.
}

# A toast: the pull request conflicts with its base. $forge is github, gitlab or other.
review-failure-merge-conflicts = { $forge ->
    [gitlab] The merge request conflicts with its target. Resolve the conflicts first.
   *[other] The pull request conflicts with its base. Resolve the conflicts first.
}

# A toast: the branch has no upstream.
review-failure-no-upstream = The branch has no upstream. Turn on setting it when pushing, or set one.

# A toast: there is nothing to push.
review-failure-nothing-to-push = There's nothing new to push.

# A toast: a git command failed.
review-failure-git = Git failed. Ensemblr's log says why.

# A toast: GitHub's CLI failed.
review-failure-gh = GitHub's CLI failed. Ensemblr's log says why.

# A toast: GitLab's CLI isn't installed or won't start.
review-failure-glab-unavailable = GitLab's CLI, glab, isn't installed or won't start.

# A toast: GitLab's CLI failed.
review-failure-glab = GitLab's CLI failed. Ensemblr's log says why.

# Why a path was refused, after "That path won't do:": it is empty.
review-path-empty = it's empty

# Why a path was refused: it starts at the root.
review-path-absolute = it starts at the root

# Why a path was refused: it contains . or .. segments.
review-path-relative = it has . or .. in it

# Why a path was refused: it reaches into the .git folder.
review-path-git-dir = it reaches into .git

# Why a path was refused: a part of it starts with a dash.
review-path-dash = a part of it starts with -

# Why a path was refused: it has a backslash or a NUL character.
review-path-character = it has a backslash or a NUL in it

# Why a path was refused: it is too long.
review-path-too-long = it's too long

# Why the forge refused a merge: the branch rules. $forge is github or gitlab.
review-merge-refused-policy = { $forge ->
    [gitlab] GitLab's merge rules refused the merge.
   *[other] GitHub's branch rules refused the merge.
}

# Why the forge refused a merge: the account's permissions. $forge is github or gitlab.
review-merge-refused-permissions = { $forge ->
    [gitlab] Your GitLab account can't merge this merge request.
   *[other] Your GitHub account can't merge this pull request.
}

# Why the forge refused a merge: the merge queue or train. $forge is github or gitlab.
review-merge-refused-queue = { $forge ->
    [gitlab] The merge train refused the merge request.
   *[other] The merge queue refused the pull request.
}

# Why the forge refused a merge: no known reason. $forge is github or gitlab.
review-merge-refused-other = { $forge ->
    [gitlab] GitLab refused the merge. Ensemblr's log says why.
   *[other] GitHub refused the merge. Ensemblr's log says why.
}

# Why the remote refused a push: it has commits this branch hasn't.
review-push-rejected-non-fast-forward = The remote has commits this branch hasn't. Pull or rebase first.

# Why the remote refused a push: a hook.
review-push-rejected-hook = A hook on the remote refused the push.

# Why the remote refused a push: credentials.
review-push-rejected-auth = The remote didn't accept your credentials.

# Why the remote refused a push: the branch is protected.
review-push-rejected-protected = The branch is protected on the remote.

# Why the remote refused a push: no known reason.
review-push-rejected-other = The remote refused the push. Ensemblr's log says why.
