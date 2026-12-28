## The Repository Settings panes: Git, Scripts, Actions, Security and the layers behind each value.

# Shown when no Project is picked in the Repository Settings list.
repo-settings-no-project = Choose a Project in the list on the left to see its settings.
# Shown while the Project's settings load.
repo-settings-loading = Reading the Project's settings…
# Over a pane, when the values come from a Workspace's branch. $branch is the branch name. Keep the `backticks` and the file name.
repo-settings-reading-branch = Values come from `.ensemblr/settings.toml` on `{ $branch }`, your own settings for this Project and config.json.
# Over a pane, when the values come from the Project's checkout. Keep the `backticks` and the file name.
repo-settings-reading-checkout = Values come from `.ensemblr/settings.toml` in the Project's checkout, your own settings for this Project and config.json.
# Shown when the Project has no committed settings file. Keep the `backticks` and the file name.
repo-settings-no-file = The Project commits no `.ensemblr/settings.toml`, so the values come from your own settings for this Project and config.json.
# Shown when settings.toml doesn't parse. $line and $column say where. Keep the `backticks` and the file name.
repo-settings-unparseable = `.ensemblr/settings.toml` doesn't parse (line { $line }, column { $column }), so its values are ignored and nothing writes to it until it's fixed.

# A layer's name, as a row says where its value comes from. Keep file names as they are.
repo-settings-source-worktreeinclude = .worktreeinclude
repo-settings-source-committed = settings.toml
repo-settings-source-personal = your own value
repo-settings-source-user-rule = a config.json rule
repo-settings-source-user-default = config.json
repo-settings-source-built-in = the default

# Where a layered row's effective value comes from, in "In effect: value · from".
repo-settings-in-effect-default = default
repo-settings-in-effect-override = your override
# What a layered row leads with. $value is the value in effect, $from where it comes from.
repo-settings-in-effect = In effect: { $value } · { $from }

# The small label over the user's own field on a layered row.
repo-settings-your-override = Your override
# Over a Setup or Archive field: it edits the file the repository shares.
repo-settings-script-shared = Shared in settings.toml
# The disclosure that hides the list of layers of a key.
repo-settings-layers-hide = Hide where it comes from
# The disclosure that lists every layer of a key. $count is the number of layers.
repo-settings-layers-show = { $count ->
    [one] Set in { $count } place
   *[other] Set in { $count } places
}
# A layer's own name in the list of layers.
repo-settings-layer-yours = Yours
# One layer in that list. $source is the layer's name, $value its value.
repo-settings-layer-line = { $source }: { $value }
# The layer whose value is in effect, in that list.
repo-settings-layer-line-winning = { $source }: { $value }, in effect

# A setting's value shown as a word.
repo-settings-value-on = On
repo-settings-value-off = Off
# An empty list of values.
repo-settings-value-nothing = nothing
# How many variables a setting holds. $count is the number.
repo-settings-variables = { $count ->
    [one] { $count } variable
   *[other] { $count } variables
}

# Section titles of the Git pane.
repo-settings-branches = Branches
repo-settings-archive-and-merge = Archive and merge
repo-settings-upstream = Push and issues
repo-settings-new-workspaces = New Workspaces

# Git pane rows: each setting's label, then the line under it.
repo-settings-git-branch-from = Branch from
repo-settings-git-branch-from-hint = New Workspaces fork from this branch.
repo-settings-git-branch-prefix = Branch prefix
repo-settings-git-branch-prefix-hint = Starts the name of every branch a Workspace cuts.
repo-settings-git-remote = Remote
repo-settings-git-remote-hint = The remote Workspaces fetch from and push to.
repo-settings-git-delete-branch = Delete the branch on archive
repo-settings-git-delete-branch-hint = Archiving a Workspace deletes the local branch it cut. The remote branch stays.
repo-settings-git-archive-after-merge = Archive after merge
repo-settings-git-archive-after-merge-hint = A Workspace whose pull request or merge request merges is archived.
# The Git pane's forge row: its label, then the line under it. Say that the host decides when it is left on automatic.
repo-settings-git-forge = Forge
repo-settings-git-forge-hint = Which forge this repository is on, when its host doesn't say. Self-managed GitLab needs GitLab here or a glab sign-in.
# The forge row's choices: the name, then the line under it. Keep each short.
repo-settings-git-forge-auto = Automatic
repo-settings-git-forge-auto-line = Decided from the host
repo-settings-git-forge-github = GitHub
repo-settings-git-forge-github-line = Pull requests, through gh
repo-settings-git-forge-gitlab = GitLab
repo-settings-git-forge-gitlab-line = Merge requests, through glab
repo-settings-git-forge-none = None
repo-settings-git-forge-none-line = No pull or merge requests
# The forge section's title in the Git pane.
repo-settings-forge = Forge
repo-settings-git-update-base = Update the base after merge
repo-settings-git-update-base-hint = A merge fast-forwards the local base branch. One with commits of its own is left alone.
repo-settings-git-set-upstream = Set the upstream on push
repo-settings-git-set-upstream-hint = A plain git push from a new Workspace sets its branch's upstream.
repo-settings-git-upstream-issues = Upstream issues
repo-settings-git-upstream-issues-hint = In a fork, issues come from the repository it was forked from.
repo-settings-git-files-to-copy = Files to copy
repo-settings-git-files-to-copy-hint = Ignored files a new Workspace gets from the checkout. Separate patterns with commas.

# What a text field shows while it is empty and has nothing to fall back to.
repo-settings-not-set = Not set
# Branch from's first choice. $branch is the branch the layers below set.
repo-settings-branch-from-default = Default ({ $branch })
repo-settings-branch-from-default-hint = Takes the branch from settings.toml or config.json.
repo-settings-branch-from-project-default = Project's default branch
repo-settings-branch-from-project-default-hint = The branch the remote names as its default.
# The first choice of a switch a layer below may decide.
repo-settings-follow-on = Default (on)
repo-settings-follow-off = Default (off)
repo-settings-follow = Default
repo-settings-follow-hint = Takes the value from settings.toml, config.json or the default.
# A switch's own choices.
repo-settings-switch-on = On
repo-settings-switch-off = Off
repo-settings-switch-hint = For this Project, whatever config.json says.
repo-settings-committed-switch-hint = Written to the Workspace's settings.toml.

# The Scripts pane: the row that names the Workspace written to, then its line.
repo-settings-writes-to = Writes to
repo-settings-writes-to-hint = The Workspace whose settings.toml takes your changes. They reach the Project when its branch merges.

# A Workspace picker with none chosen.
repo-settings-choose-workspace = Choose a Workspace
# The default run script picker with none set.
repo-settings-no-default-script = None
# A Workspace in that picker. $branch is its branch name; a long one is cut to 30 characters, so keep this short.
repo-settings-on-branch = On branch { $branch }
# Title shown when there is no live Workspace to write scripts onto.
repo-settings-no-workspace-title = No Workspace to write to
# Why there is no Workspace to write to. Keep the `backticks` and the file name.
repo-settings-no-workspace = Scripts are saved in a Workspace's `.ensemblr/settings.toml` and reach the Project when that branch merges. Ensemblr never writes the Project's own checkout.
# Button: make a Workspace and stay here to write to it.
repo-settings-new-workspace = Create a Workspace for scripts
# The same button while the Workspace is being made.
repo-settings-creating-workspace = Creating…
# Section title for the lifecycle scripts.
repo-settings-lifecycle = Lifecycle
# The setup script's row: label, then the line under it.
repo-settings-setup = Setup
repo-settings-setup-hint = Runs when a Workspace opens, unless nothing it depends on changed.
# The archive script's row: label, then the line under it.
repo-settings-archive = Archive
repo-settings-archive-hint = Runs before a Workspace is archived.
# A command field's empty text.
repo-settings-no-command = No command
# The run mode row: label, then the line under it.
repo-settings-run-mode = Run scripts in
repo-settings-run-mode-hint = Whether a Run script may run in several Workspaces at once.
# A run mode's name, then the line under it.
repo-settings-run-mode-concurrent = Several Workspaces at once
repo-settings-run-mode-concurrent-hint = Starting a script leaves it running elsewhere.
repo-settings-run-mode-nonconcurrent = One Workspace at a time
repo-settings-run-mode-nonconcurrent-hint = Starting a script stops the Run scripts in the Project's other Workspaces.
# The "run after setup" row: label, then the line under it.
repo-settings-auto-run = Run after setup
repo-settings-auto-run-hint = Starts the default Run script once setup finishes.

# Section title of the Run scripts list.
repo-settings-run-scripts = Run scripts
# The line under that title. "Run tab" is the Dock's tab of that name.
repo-settings-run-scripts-line = Commands the Dock's Run tab starts.
# Shown when the Project has no run script yet.
repo-settings-no-run-scripts = No Run scripts yet.
# A run script's line when it is the default and has places. $places is a comma-separated list of places.
repo-settings-run-script-default-available = The default script. Available in { $places }.
# A run script's line when it is the default.
repo-settings-run-script-default = The default script.
# A run script's line. $places is a comma-separated list of places.
repo-settings-run-script-available = Available in { $places }.
# The default script's row: label, then the line under it.
repo-settings-default-script = Default script
repo-settings-default-script-hint = The one the Dock starts first, and Run after setup starts.
# The icon picker's tooltip. $icon is the icon's name, such as "Shield check".
repo-settings-icon-tip = Icon: { $icon }
# Remove a run script (a button's accessible label). $name is the script's name.
repo-settings-remove = Remove { $name }
# The question before removing a run script. $name is the script's name.
repo-settings-remove-question = Remove { $name }?
# The remove button.
repo-settings-remove-button = Remove
# Shown when a new script has no name.
repo-settings-needs-name = Give the script a name.
# Shown when a new script has no command.
repo-settings-needs-command = Give the script a command to run.
# Shown when a new script's name is already used.
repo-settings-name-taken = A Run script already has that name.
# Shown when a request is made while the computer that holds the Project isn't connected.
repo-settings-not-connected = The computer that holds this Project isn't connected, so nothing was read or saved.
# Shown when the settings file changed since it was read.
repo-settings-scripts-changed = The file changed since it was read, so nothing was saved. Make the change again.
# The line under the question before removing a run script. Keep the file name.
repo-settings-remove-script-line = It goes from this Project's settings.toml. Add it again to bring it back.
# The new script's name field label.
repo-settings-new-name = Name
# The new script's command field label.
repo-settings-new-command = Command
# The button that adds the new script.
repo-settings-add = Add
# The new script's row: label, then the line under it. "dev" is an example script name.
repo-settings-add-script = Add a Run script
repo-settings-add-script-hint = A name, such as dev, and the command it runs.

# Settings file pane: the section about edits made in the checkout.
repo-settings-stranded-section = Edits in the checkout
# The checkout's file has edits that are on no branch. Keep the `backticks` and the file name.
repo-settings-stranded = The checkout's `.ensemblr/settings.toml` has edits that aren't on any branch. Publish them to a Workspace, and they reach the Project when its branch merges.
# Nothing is stranded in the checkout. Keep the `backticks` and the file name.
repo-settings-not-stranded = The checkout's `.ensemblr/settings.toml` matches its last commit: nothing to publish.
# The Workspace picker's row here: label, then the line under it.
repo-settings-publish-to = Publish to
repo-settings-publish-to-hint = The Workspace whose settings.toml takes the checkout's edits.
# Button: preview the merge.
repo-settings-preview = Preview merge

# Button: publish the checkout's edits onto a Workspace. $workspace is its name.
repo-settings-publish = Publish to { $workspace }
# What the preview's diff is. $workspace is the Workspace's name. Keep the file name.
repo-settings-preview-heading = These lines change in { $workspace }'s settings.toml:
# The merge changes nothing. $workspace is the Workspace's name.
repo-settings-nothing-to-merge = Nothing to merge: { $workspace } already has these settings.
# The merge conflicts. $count is the number of conflicts, $workspace the Workspace's name.
repo-settings-conflicted = { $count ->
    [one] The merge has { $count } conflict, so neither file changed. Edit { $workspace }'s file by hand.
   *[other] The merge has { $count } conflicts, so neither file changed. Edit { $workspace }'s file by hand.
}
# Published, with where the old file is. $workspace is the Workspace's name, $path where its file from before is kept. Keep the `backticks`.
repo-settings-published = Published to { $workspace }. Its file from before is at `{ $path }`.
# The restore row: label, then the line under it.
repo-settings-restore = Restore the checkout's copy
repo-settings-restore-hint = Puts the checkout's file back to its last commit, once the edits are safe on a branch.
# The restore button.
repo-settings-restore-button = Restore
# The question before restoring. Keep the `backticks` and the file name.
repo-settings-restore-question = Put the checkout's `.ensemblr/settings.toml` back to its last commit? A copy of the edited file is kept first.
# The restore dialog's confirm button.
repo-settings-restore-confirm = Restore
# The restore dialog's cancel button.
repo-settings-cancel = Cancel
# Restored, with where the edited copy is. $path is that copy's path. Keep the `backticks`.
repo-settings-restored = Restored. The checkout's edited copy is at `{ $path }`.

# Actions pane: the line over the prompts. Keep the file name.
repo-settings-actions-line = Your own text steers each action for you only. Your team gets the shared text from settings.toml.
# Actions pane: the prompts' section title.
repo-settings-prompts = Action prompts
# A prompt's label, then the line under it.
repo-settings-prompt-code-review = Code review
repo-settings-prompt-code-review-hint = Steers the Review button.
repo-settings-prompt-create-pr = Create pull or merge request
repo-settings-prompt-create-pr-hint = Steers Create pull or merge request.
repo-settings-prompt-fix-errors = Fix errors
repo-settings-prompt-fix-errors-hint = Steers Fix errors.
repo-settings-prompt-resolve-conflicts = Resolve conflicts
repo-settings-prompt-resolve-conflicts-hint = Steers Resolve conflicts.
repo-settings-prompt-branch-rename = Branch names
repo-settings-prompt-branch-rename-hint = Steers the names agents give branches.
repo-settings-prompt-general = Every new chat
repo-settings-prompt-general-hint = Goes before the first message of every new chat in this Project.
# The committed text's label. Keep the file name.
repo-settings-shared = Shared in settings.toml
# The chip of a prompt whose committed text applies. Keep the file name.
repo-settings-from-settings-toml = From settings.toml
# Where the shared text comes from instead, when it isn't committed. $source is a layer's name.
repo-settings-shared-from = From { $source }
# Shown when a prompt has no shared text.
repo-settings-no-shared = No shared text.

# The user's own text's label.
repo-settings-yours-label = Your text
# The user's own text's empty field.
repo-settings-yours-placeholder = Your own text for this action
# Says that the user's own text wins over the shared text.
repo-settings-yours-wins = Your text replaces the shared text for you only.

# Security pane: the section title.
repo-settings-permission-mode = Permission mode
# The line under it.
repo-settings-permission-line = How far this Project's agents act without asking, on this computer. A Workspace's own mode wins over it.
# The choice that follows the lower layers. Keep the file name.
repo-settings-follow-config = Follow config.json
# The same choice naming the mode it gives now. $mode is a Permission mode's name.
repo-settings-follow-config-mode = Follow config.json: { $mode }
repo-settings-follow-config-hint = The mode config.json gives this Project.
# A Permission mode's name, then the line under it.
repo-settings-mode-workspace-trusted = Workspace trusted
repo-settings-mode-workspace-trusted-hint = Work inside the Workspace runs freely; leaving it asks first.
repo-settings-mode-approval-required = Approval required
repo-settings-mode-approval-required-hint = Every write asks first.
repo-settings-mode-read-only = Read only
repo-settings-mode-read-only-hint = Agents change nothing.

# Environment pane: the variables in effect.
repo-settings-variables-in-effect = In effect
# The line under them.
repo-settings-variables-in-effect-line = What this Project's agents, Run scripts and terminals get, and where each comes from.
# Shown when the Project has no variables.
repo-settings-no-variables = No variables for this Project.
# A variable that is the user's own.
repo-settings-variable-yours = Yours
# A variable's source. $source is a layer's name.
repo-settings-variable-from = From { $source }
# A variable's source when a higher layer hides the user's own. $from is the text of the source above.
repo-settings-variable-shadowed = { $from }, over yours
# The user's own variables, as a section title.
repo-settings-yours = Yours
# The line under them. Keep NAME=value and the file names as they are.
repo-settings-yours-line = One NAME=value a line, for this Project on this computer. settings.toml wins over them name by name; they win over config.json.
# A line that isn't NAME=value. $line is its number. Keep NAME=value as it is.
repo-settings-bad-variable = Line { $line } isn't NAME=value with a name of letters, digits and _, so nothing was saved.
