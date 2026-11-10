# A busy Workspace shows it, and the PR band sits in the title band

The daemon has always said what is happening to a Workspace in `WorkspaceSummary.state` (`Creating`, `Archiving`, `Restoring`, `Deleting`, `Missing`), but the app never read it. A Workspace being archived looked and behaved like any other until it vanished, and one whose worktree was gone looked usable. The PR band (ADR 0150) lived inside the Checks tab, so it was out of sight on Changes and All files and gone with the right panel closed. It offered Create PR on a merged PR, where Ensemblr 0.2 offers archiving the Workspace (its ADR 0035; guide 08: with archive-on-merge off, "archiving is offered rather than performed"), and it kept Merge clickable while an agent was mid-turn.

## Decision

**A busy Workspace says so everywhere it shows, and waits.** While the daemon's state is `Creating`, `Archiving`, `Restoring` or `Deleting`, its sidebar row, Board card and History row show a spinner and "Archiving…" (and so on). The open Workspace sits under a dimmed cover that takes no clicks, with the same words and one line on what is happening. Its Workspace, terminal, run-script, PR and merge commands are disabled with the reason, and the composer keeps the draft and says why it can't send. The app marks the Workspace busy the moment the user confirms Archive, Restore or Delete, until the request answers, so there is no gap before the daemon's first event. `model::work_state` holds the rule.

**A `Missing` Workspace says its worktree is missing**, on its row and card and in a banner over the open Workspace with Restore and an archive button (ADR 0154 makes both work).

**The PR band sits in the title band**, before Open in, for the shown Workspace on GitHub when it has a PR or something to make one from (uncommitted files, or commits not on the base or not pushed), whether the right panel is open or not, so the right panel's tab strip lines up with the chat's. It is one capsule as tall as the title band's buttons, tinted as Ensemblr 0.2 tints its header (`model::review::checks::band_tone`): purple once merged (18% with a 70% border); amber while checks run or work isn't committed or pushed; red while checks fail or the branch conflicts with its base, with or without a PR; green when ready to merge; neutral otherwise. Amber, green and red fill at 12%, which keeps red text above 4.5:1 in light mode. Amber is the attention hue, which ADR 0138 kept for agents; the owner asked for it here as in 0.2. It holds the PR chip, the deployment preview chip (Vercel's or Netlify's mark from the URL's host, else a globe), the state words, the next action, and a ⋮ that shows only when it has rows. Below 1200 px the preview chip goes, and below 1100 px the state words go. The merge and refresh failures show at the Checks tab's top. The rules live in `model::review::checks` (`next`, `extras`, `primary`, `new_work`). The Checks feed is followed whenever a Workspace shows.

**The band's action button is neutral**, white with dark text in dark mode and the inverse in light mode, as 0.2's was; the accent blue clashed with the tints.

**A merged PR's actions are Continue (ADR 0156), then Archive…**: Continue as a dashed purple outline, Archive… as the neutral primary, opening the sidebar's archive dialog. The fresh-PR rows join a ⋮ only while the worktree holds work the PR doesn't (uncommitted files, or a `HEAD` past the PR's head). A PR closed unmerged keeps Create PR as its action and adds Archive… to the menu.

**While one of the Workspace's agents is inside a turn, or the Workspace itself is busy, the actions are a spinner.** Starting, running, or waiting for an approval or an answer counts; a plan waiting for review does not, since the agent is waiting for the user. Merge, Create, Update and Mark ready are disabled in the menu and in the command table, so the palette and shortcuts agree.

**The band's words are short**: "PR" for pull request, "Fix" for "Fix errors", the chip opens the PR on GitHub instead of a menu row, and the compact copy's state is an icon with its words in the tooltip.

## Considered options

- **A modal over the whole window while archiving.** Archiving can take tens of seconds (the archive script, copying `.context/`), and other Workspaces should stay usable meanwhile.
- **The band above the right panel's tabs, with a compact copy in the chat tab strip.** Built first; it pushed the right panel's tab strip below the chat's, so their bottom borders didn't line up, while the title band had room to spare.
- **Follow Checks only while its tab shows.** Cheaper, but the band now shows on every tab and in the chat tab strip, and would show stale or no state.

## Consequences

- ADR 0150's band moves to the title band; its chip and one action stay, and its tint gains a merged purple (`Hues.merged`, `Tone::Merged` in `ensemblr-ui`).
- The shown Workspace always has a Checks subscription, so its PR is refreshed from GitHub while it shows even with the panel closed.
- The cover hides the open Workspace's content while it is busy; a delete that answers before the daemon's removal event may show the old row for a moment.
