# A Workspace's PR mark agrees with the PR band

Amends ADR 0138's table of Workspace git marks and ADR 0155's band.

Amended by ADR 0165: a merged pull request's mark is purple, as its band is, and a conflict draws a merge conflict icon of its own in red.

The sidebar, Board and palette draw a Workspace at rest by its pull request's pill, which the daemon refreshes for every Workspace. The PR band in the title band (ADR 0155) reads the shown Workspace's Checks view: the same pill, plus the uncommitted files, the unpushed commits and the conflicts with the base found in the worktree. The two disagreed in four ways the owner reported:

- A pull request ready to merge was attention yellow in the sidebar and green in the band. The band's amber means "still waiting" (checks running, work not pushed), so the yellow mark read as a pull request that wasn't ready yet.
- A pull request that conflicts with its base was a muted open pull request in the sidebar and red in the band.
- The band's words named only the pill. With uncommitted or unpushed work the band turned amber but still said "Ready to merge".
- An open pull request is asked about every two minutes. GitHub answers `UNKNOWN` for its merge state for a few seconds after checks finish or the base moves, and that answer reads as plain open, so a Workspace often turned ready only up to two minutes later, or as soon as the user opened it, which asks GitHub at once.

## Decision

**A Workspace's git mark takes the band's colour for the same state.** Checks running is the pull request icon in attention yellow, the band's amber. Ready to merge is the pull request with a check in green. A failing check and a conflict are the crossed circle in red. Draft, open, merged, closed, a branch with no pull request and an archived Workspace stay muted. The bell is still the only "an agent needs you" icon, so yellow on a pull request icon is never read as an agent waiting.

**The pill gains Conflicting.** The daemon's pill is Conflicting when GitHub says the open pull request is `CONFLICTING` or its merge state is `DIRTY`. It comes after Draft and before failing checks, as the band orders conflicts before checks. Every row hears it with the pill, so a Workspace that isn't shown shows its conflicts too. The band also counts it as a conflict, beside the ones the worktree finds.

**An open pull request whose merge GitHub hasn't worked out is asked about every 30 seconds**, as one whose checks run (`pr::unsettled`, `TierFacts::unsettled`). It settles within seconds, so this adds a call or two per pull request at most.

**The band says what its colour shows.** Its words follow `band_tone`'s order: merged first, then "Uncommitted changes", then "Changes not pushed", then "Conflicts", then the pill's words. Without a pull request it still says the first three. While an open or draft pull request lacks work the worktree holds, its action is Update PR, which asks the agent to push the work and bring the pull request's title and description in line. Merge… stays in the ⋮.

**The band follows the worktree.** While a Workspace's Checks feed is followed, every watcher batch sends its Checks view again, at most one at a time and a second apart, so a commit, an edit or a push changes the band without waiting for GitHub.

## Considered options

- **The daemon works out uncommitted files, unpushed commits and local conflicts for every Workspace and puts them on its summary**, so a row would show them too. That is a status walk and a merge of the base for every Workspace on every watcher batch, which ADR 0108's fifty agents can't afford, and a new summary field. Ensemblr 0.2's sidebar showed uncommitted files only on the open Workspace's row.
- **The app folds the shown Workspace's Checks view into its own row's mark.** The row would change colour as the user moves between Workspaces, which is the "only updates when I open it" fault this ADR removes.
- **Ask GitHub every 30 seconds about every open pull request.** Two `gh` calls per Workspace every 30 seconds runs into GitHub's hourly limit with a few dozen Workspaces, for answers that rarely change.

## Consequences

- A row shows its pull request as GitHub sees it. Work only the worktree holds shows in the band, the Checks tab and the Changes tab, not on the row.
- ADR 0138's "ready to merge is attention yellow" and the design language's "ready to merge is Needs you" no longer hold; both now point here.
- `PrPill` has a variant more. App and daemon ship together, so no reader meets a variant it doesn't know.
- The shown Workspace reads its Checks view again on file changes: its git status, its uncommitted count and its conflicts, which are cached by heads.
