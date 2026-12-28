## Issue pickup in Repository → Scripts (ADR 0275): its rows, its Add and Edit dialog, the ready marker's menu and a run's record. Tracker names, branches, Workspace names, spans and file names stay as written.

# The section's title.
pickup-title = Issue pickup
# What the section is for.
pickup-intro = Starts agents on the issues that are ready.
pickup-empty = This Project picks up no issues.
pickup-loading = Reading the pickups…
# Button that opens the dialog for a new pickup.
pickup-add = Add pickup
pickup-edit = Edit
# Menu item of a row.
pickup-remove = Remove…
# Menu item on a pickup the Workspace removes: puts the block back.
pickup-keep = Keep It
# Button that opens the menu of statuses and labels.
pickup-choose = Choose
# Tooltip of a row's ⋯ button.
pickup-more = More
# A refused write: somebody else changed settings.toml meanwhile.
pickup-file-changed = The file changed since it was read, so nothing was saved. Make the change again.
pickup-file-unwritable = Nothing was saved. Writing this would lose something in settings.toml, so make the change in the file.

# The card of teams and projects whose issues are picked up.
pickup-scope-title = Issues from
pickup-scope-linear-teams = Linear teams
pickup-scope-linear-teams-hint = Also decides which Linear issues the Backlog shows here.
pickup-scope-linear-teams-all = Every team of these Linear projects
pickup-scope-linear-projects = Linear projects
pickup-scope-linear-projects-all = Every Linear project of these teams
pickup-scope-kaneo-projects = Kaneo projects
# A list of teams or projects with nothing in it. $tracker is Linear or Kaneo.
pickup-scope-none = None: { $tracker } issues aren't picked up
pickup-scope-add-team = Add team
pickup-scope-add-linear-project = Add Linear project
pickup-scope-add-kaneo-project = Add Kaneo project
# Tooltip of a chip's × button. $name is the team or project.
pickup-scope-remove-tip = Remove { $name }
# Under a list that the Workspace changes. $entries is the list on the base branch.
pickup-scope-merged = On the base branch: { $entries }
pickup-scope-merged-none = On the base branch: none
# Under a list of the file that isn't used, because the user picked links for the tracker in Repository → Issues. $tracker is Linear or Kaneo.
pickup-scope-picked = Not used: the { $tracker } links picked under { settings-pane-issues } count instead.
# Under the name of a tracker, Linear or Kaneo, over the teams and projects picked for it.
pickup-scope-from-app = Picked under { settings-pane-issues }.
# Tooltip of a chip no connected account knows.
pickup-scope-unknown = No connected account has this.
pickup-scope-repository = Repository

# Before the ready status or label of a row, which follows it.
pickup-row-marked = Issues marked
# $active is how many picked-up Sessions are at work, $limit how many are allowed.
pickup-row-at-work = { $active } of { $limit } at work
# $limit is the most Sessions at once, 1 to 10.
pickup-row-at-most = At most { $limit } at once
# On the row of a pickup whose ready issues go to one Session, and where it is approved.
pickup-row-batched = One Session for all ready issues
# A change from that back to a Session per issue.
pickup-row-unbatched = One Session for each issue
# $ago is a span such as 4m. $started and $left are counts of issues.
pickup-row-latest = Latest { $ago } ago: started { $started }, left out { $left }
# $ago is a span such as 4m.
pickup-row-latest-none = Latest { $ago } ago: no issue was ready
pickup-row-latest-checked = Latest { $ago } ago: checked for archive
pickup-row-changed = Its status or prompt changed since you turned it on. Check it and turn it on again.
# Under a pickup that is off because what is picked under Repository → Issues is no longer what it was when the user turned it on.
pickup-row-links-changed = Its Issue links changed since you turned it on. Check them under { settings-pane-issues } and turn it on again.
pickup-repository-changed = Its issues came from { $approved } when you turned it on. They come from { $now } now. Turn it on again to use that.
pickup-repository-gone = Its issues came from { $approved } when you turned it on. No repository is read now. Turn it on again.
pickup-repository-new = No repository was read when you turned it on. Its issues come from { $now } now. Turn it on again to use that.
pickup-row-not-merged = Not merged
# Over the keys the Workspace changes. $branch is the Workspace's branch.
pickup-row-after-merge = After { $branch } merges:
# A pickup the Workspace removes. $branch is its branch.
pickup-row-removed = { $branch } removes it. It runs until that is merged.
# Tooltip of the switch of a pickup that isn't merged.
pickup-row-switch-not-merged = Merge it first: only what is on the base branch runs.

pickup-skip-linear = Linear issues aren't picked up: name at least one team or Linear project.
pickup-skip-kaneo = Kaneo issues aren't picked up: name at least one Kaneo project.
# $tracker is Linear or Kaneo. The pick made in Repository → Issues is damaged on that Machine.
pickup-skip-links-unreadable = { $tracker } issues aren't picked up: what was picked under { settings-pane-issues } can't be read.
# $key is a Linear team's key.
pickup-skip-team-ambiguous = { $key } is a team in more than one Linear organization, so it is skipped. Pick the team from the list to name the right one.
# $key is a Kaneo project's key.
pickup-skip-project-ambiguous = More than one Kaneo organization has a Kaneo project { $key }, so it is skipped. Pick the Kaneo project from the list to name the right one.
pickup-forge-unknown = Couldn’t identify the repository’s forge. If you only use Linear or Kaneo, set git.forge = "none".
pickup-skip-unknown-link = No connected { $tracker } account has { $name }, so no issue is picked up from it.
pickup-skip-unknown-marker = There is no label or open status called { $marker } ({ $trackers }), so no issue is ready.

pickup-form-add-title = Add an issue pickup
# $name is the pickup.
pickup-form-edit-title = Edit { $name }
pickup-form-name = Name
pickup-form-status = Ready status
pickup-form-label = Ready label
pickup-form-status-or-label = Ready status or label
pickup-form-prompt = Prompt
pickup-form-prompt-hint = The issue's link is added after it.
# Field label: how often it looks for issues.
pickup-form-every = Every
# Field label: the most Sessions at once.
pickup-form-at-most = At most
# After the At most field.
pickup-form-at-most-unit = issues at once
# After the At most field when the ready issues go to one Session.
pickup-form-at-most-unit-batched = Sessions at once
pickup-form-batch = Take ready issues together
# $count is the most issues one Session takes.
pickup-form-batch-help = One Session takes all ready issues, up to { $count } at a time.
# $workspace is the Workspace whose settings.toml is written.
pickup-form-saved-in = Saved in { $workspace }. It counts once that branch is merged.
pickup-form-turns-off = It turns off when this is merged, until you turn it on again.
pickup-form-stale = The file changed since this dialog opened. Close it and open it again.
pickup-form-add = Add
pickup-form-save = Save
pickup-form-saving = Saving…

pickup-problem-name = Use letters, digits and hyphens, at most 64.
pickup-problem-name-taken = Another automation has this name.
pickup-problem-marker = Write the status or label.
pickup-problem-prompt = Write a prompt.
pickup-problem-goal = A prompt can’t be a /goal command: only you can set a goal.
pickup-problem-every = Write a whole number and s, m or h, such as 15m.
pickup-problem-every-short = The shortest interval is 1m.
pickup-problem-at-most = Write a number from 1 to 10.

# A group of the ready marker's menu. $forge is GitHub or GitLab.
pickup-choices-labels = { $forge } labels
pickup-choices-reading = Reading the statuses…
pickup-choices-reading-labels = Reading the labels…
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-choices-failed = { $tracker } can't be read now. You can still type the name.
pickup-choices-no-team = Name a team first.
pickup-choices-no-project = Name a Kaneo project first.
# $tracker is Linear or Kaneo. Every link was removed under Repository → Issues, which counts instead of the file.
pickup-choices-none-picked = No { $tracker } issues are picked up: nothing is picked under { settings-pane-issues }.
pickup-choices-no-status = { $tracker } has no open status with this name.
pickup-choices-no-label = { $tracker } has no label with this name.
# $teams is a list of Linear team keys.
pickup-choices-partly = Not in every team: missing in { $teams }.
# $projects is a list of Kaneo project keys.
pickup-choices-partly-projects = Not in every Kaneo project: missing in { $projects }.

pickup-remove-title = Remove { $name }?
# $workspace is the Workspace whose settings.toml is written.
pickup-remove-body = It goes from { $workspace }'s settings.toml. The pickup runs until that branch is merged.
pickup-remove-body-unmerged = It goes from { $workspace }'s settings.toml.
pickup-remove-ok = Remove

pickup-run-show = Show run
# $name is the pickup.
pickup-run-title = Latest run of { $name }
pickup-run-started = Started
pickup-run-left-out = Left out
# A reason issues were left out; their identifiers follow it.
pickup-run-taken = Already has a Workspace
pickup-run-over-limit = Over the limit
# $reason says why.
pickup-run-not-created = Its Workspace wasn't made: { $reason }
pickup-run-interrupted = Stopped before it was started
# After the first identifiers of a long list.
pickup-run-more = and { $count } more
pickup-run-more-left-out = { $count ->
        [one] { $count } more issue was left out.
       *[other] { $count } more issues were left out.
    }
pickup-run-none-ready = No issue was ready.
pickup-run-archive-check = Checked whether finished Workspaces can be archived. New issues wait for the interval.
pickup-run-looking = Looking for ready issues…
# After an issue whose agent never started. $reason says why.
pickup-run-not-started = Its agent didn't start: { $reason }
pickup-run-starting = Starting its agent…
# Where an issue's Workspace name would be once it is gone.
pickup-run-gone = Workspace removed
pickup-run-archived = { $workspace } (archived)
pickup-run-not-connected = Not signed in to { $tracker } there.
pickup-run-truncated = { $tracker } has more issues than one run reads.
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-run-unread = { $tracker } couldn't be read.
# $tool is gh or glab.
pickup-run-unread-missing = { $tracker } couldn't be read: { $tool } isn't installed.
pickup-run-unread-signed-out = { $tracker } couldn't be read: { $tool } isn't signed in.
pickup-run-unread-limited = { $tracker } couldn't be read: it is limiting requests.
