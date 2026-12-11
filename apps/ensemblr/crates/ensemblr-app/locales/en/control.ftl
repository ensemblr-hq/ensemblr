## Agent control: failure notices and the confirmation card an agent's request opens.

# What the daemon says when agents can't reach Ensemblr's control layer.
control-failure-unavailable = Agents can't reach Ensemblr right now.
# A confirmation answered or withdrawn before the user's answer arrived.
control-failure-unknown-confirmation = That request was already answered or withdrawn.

# Who asks, as a sentence's subject: an agent whose tab the app doesn't know yet.
control-asker-unknown-tab = An agent
# Who asks, as a sentence's subject: an agent running in a Workspace terminal.
control-asker-terminal = An agent in a terminal

# The card's title. $who is the asker, $action what it wants to do ("merge the pull request").
control-title-write = { $who } wants to { $action }
# The card's title for a peer request. $who is the asker.
control-title-peer = { $who } wants to start a peer conversation
# The card's title for a frontier model. $who is the asker, $model the model's name.
control-title-frontier = { $who } wants to use { $model }
# The card's title for a settings change. $who is the asker.
control-title-settings = { $who } wants to change Ensemblr's settings

# Why Ensemblr asks, under the title.
control-why-write = This Workspace asks before an agent changes anything in it.
# Why Ensemblr asks about a peer, under the title.
control-why-peer = A peer is a second agent working in this same checkout, so Ensemblr always asks.
# Why Ensemblr asks about a frontier model, under the title.
control-why-frontier =
    It's a frontier model, which costs more. If you approve, agents in this Workspace can use it until Ensemblr restarts.
# Why Ensemblr asks about a settings change, under the title.
control-why-settings = Ensemblr always asks before an agent changes its settings.

# The line that says which tab asked, when it isn't the one in front. $tab is the tab's title.
control-from-tab = From the tab “{ $tab }”

# What a merge reaches when its base isn't known. $branch is the branch's name.
control-target-into-base = { $branch } into its base
# What a merge reaches: the branch and the base it merges into.
control-target-merge = { $branch } → { $base }

# The primary answer on a merge's card; keep it short.
control-approve-merge = Merge
# The primary answer when one setting changes; keep it short.
control-approve-change-setting = Change setting
# The primary answer when several settings change; keep it short. $count is more than one.
control-approve-change-settings = Change { $count } settings

# The permission card's primary answer; keep it short.
control-allow = Allow
# The permission card's secondary answer; keep it short.
control-deny = Deny

# The answer didn't reach the daemon.
control-not-sent = Couldn't send your answer. Try again.

# A setting's new value: its default.
control-value-default = Default
# A switch's new value.
control-value-on = On
# A switch's new value.
control-value-off = Off

# What an op does, as the rest of "wants to …": the op isn't in the table.
control-action-unknown = change something in this Workspace
# What an agent wants to do, as the rest of "wants to …".
control-action-spawn-chat-tab = open a Chat tab
control-action-start-conversation = start a conversation
control-action-send-follow-up = send a follow-up to another chat
control-action-message-concierge = message the Concierge
control-action-close-tab = close a Chat tab
control-action-start-terminal = start a terminal
control-action-stop-terminal = stop a terminal
control-action-write-terminal = type into a terminal
control-action-run-queued = run a command in the Compute queue
control-action-cancel-job = cancel a Compute queue job
control-action-open-tab = open a tab
control-action-focus-tab = bring a Chat tab forward
control-action-focus-dock-tab = bring a terminal forward
control-action-focus-panel = bring a panel forward
control-action-focus-workspace = switch to another Workspace
control-action-create-workspace = create a Workspace
control-action-set-workspace-status = move this Workspace on the Board
control-action-merge-pull-request = merge the pull or merge request
control-action-set-name = rename its chat
control-action-set-branch-name = rename the branch
control-action-set-summary = set its chat's summary
control-action-add-diff-comments = add Review comments
control-action-resolve-diff-comments = resolve Review comments
control-action-start-review = start a review
control-action-linear-create-comment = comment on a Linear issue
control-action-linear-create-issue = file a Linear issue
control-action-linear-update-issue = update a Linear issue

# A settings section's name, as Settings names it.
control-section-general = General
control-section-models = Models
control-section-providers = Providers
control-section-git = Git
control-section-appearance = Appearance
control-section-concierge = Concierge
control-section-experimental = Experimental
