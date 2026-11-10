# A busy Workspace shows it, and the PR band sits over every tab

The daemon has always said what is happening to a Workspace in `WorkspaceSummary.state` (`Creating`, `Archiving`, `Restoring`, `Deleting`, `Missing`), but the app never read it. A Workspace being archived looked and behaved like any other until it vanished, and one whose worktree was gone looked usable. The PR band (ADR 0150) lived inside the Checks tab, so it was out of sight on Changes and All files and gone with the right panel closed. It offered Create PR on a merged PR, where Ensemblr 0.2 offers archiving the Workspace (its ADR 0035; guide 08: with archive-on-merge off, "archiving is offered rather than performed"), and it kept Merge clickable while an agent was mid-turn.

## Decision

**A busy Workspace says so everywhere it shows, and waits.** While the daemon's state is `Creating`, `Archiving`, `Restoring` or `Deleting`, its sidebar row, Board card and History row show a spinner and "Archiving…" (and so on). The open Workspace sits under a dimmed cover that takes no clicks, with the same words and one line on what is happening. Its Workspace, terminal, run-script, PR and merge commands are disabled with the reason, and the composer keeps the draft and says why it can't send. The app marks the Workspace busy the moment the user confirms Archive, Restore or Delete, until the request answers, so there is no gap before the daemon's first event. `model::work_state` holds the rule.

**A `Missing` Workspace says its worktree is missing**, on its row and card and in a banner over the open Workspace with Restore and an archive button (ADR 0154 makes both work).

**The PR band sits above the All files, Changes and Checks tabs**, on every tab, with the merge and refresh failure banners under it. When the right panel is closed, or the sidebar leaves it no room, a compact copy sits at the right end of the chat tab strip: the PR chip, the state as the sidebar's PR mark, the same action and the ⋮ menu. Both read the same model (`model::review::checks`: `next`, `extras`, `primary`). The Checks feed is followed whenever a Workspace shows, not only on its tab.

**A merged PR's action is Archive…**, which opens the sidebar's archive dialog; its menu offers a fresh PR. A PR closed unmerged keeps Create PR as its action and adds Archive… to the menu.

**While one of the Workspace's agents is inside a turn, the action is a spinner.** Starting, running, or waiting for an approval or an answer counts; a plan waiting for review does not, since the agent is waiting for the user. Merge, Create, Update and Mark ready are disabled in the menu and in the command table, so the palette and shortcuts agree.

**The band's words are short**: "PR" for pull request, "Fix" for "Fix errors", the chip opens the PR on GitHub instead of a menu row, and the compact copy's state is an icon with its words in the tooltip.

## Considered options

- **A modal over the whole window while archiving.** Archiving can take tens of seconds (the archive script, copying `.context/`), and other Workspaces should stay usable meanwhile.
- **Continue, beside Archive, on a merged PR.** Ensemblr 0.2 offers moving the Workspace onto a numbered successor branch. It needs a daemon operation of its own (fetch the base, branch, replay later commits) and is left for later.
- **Follow Checks only while its tab shows.** Cheaper, but the band now shows on every tab and in the chat tab strip, and would show stale or no state.

## Consequences

- ADR 0150's band is moved, not redrawn: its tint, chip and one action stay.
- The shown Workspace always has a Checks subscription, so its PR is refreshed from GitHub while it shows even with the panel closed.
- The cover hides the open Workspace's content while it is busy; a delete that answers before the daemon's removal event may show the old row for a moment.
- Continue on a merged PR is not built.
