# The Changes and Checks tabs follow Ensemblr 0.2's look

Amended by ADR 0155: the PR band leaves the Checks tab for the title band, its action button is neutral, a merged PR is purple and offers Continue and Archive…, and a spinner holds the actions while the Workspace's agents work. The Checks tab keeps the merge and refresh failures at its top.

Amended by ADR 0291: a tab's tools float over the top of its content, and sit at the end of the tab strip only on a panel wide enough for them.

Amended by ADR 0333: a tab's tools no longer sit in the tab strip at any width.

ADR 0103 made Ensemblr 0.2's layouts no source for the new app, and ADR 0116 designed its UI from scratch. The right panel's Changes and Checks tabs came out denser in places and looser in others than 0.2's: a toolbar row over the files, a status letter and a checkbox on every file row, large section headings, and comments that wrap to three lines. The owner asked for both tabs to look like they did in 0.2, and allowed reading 0.2's React source to get there.

## Decision

**Both tabs take 0.2's layout.** The Changes tab has no toolbar. Its source menu (a `⋮`, or a badge naming the picked source with a ✕ that returns to All changes) and its list or folder toggle sit at the end of the tab strip. A file row shows a file-type icon, then its path in mono with the folder part muted and cut before the file name, which is never cut. At its end come a tick once it is viewed, the line counts in the diff colours with a letter for added, untracked, deleted and renamed files, and a square status mark. A viewed row draws at half opacity. Under the pointer the row's end becomes one button that marks it viewed or not, which replaces the checkbox.

The Checks tab leads with a status band pinned at its top: a tint for the pull request's tone, its number as a chip that opens it on GitHub, its state, the one next action, and a menu for the other actions. The sections follow in 0.2's order: the pull request's title and description, Git status, Conflicts, Checks, Comments, then Your todos. Section headers are small, semibold and muted. A check, a comment and a todo each take one 28 px row.

**This amends ADR 0103 for these two tabs only.** Agents may read 0.2's `review-files/`, `checks-panel/` and `right-sidebar-header/` components in `apps/desktop/src/renderer/components/workbench-shell/` to learn how they look. Their code is still not ported, translated or paraphrased.

**The rest stays the new app's.** The type ramp, the theme's colours, the 28 px row height and the bundled Lucide icons are unchanged. ADR 0138 keeps yellow for agents, so a modified file's mark is muted where 0.2 drew it amber, and a pull request whose checks are running has no tint where 0.2 tinted it amber. A ready or merged pull request tints green and a failing one red.

**The band lives inside the Checks tab.** In 0.2 it sat above the tab strip and showed on every tab. Here the right panel's tab strip shares one 36 px row with the chat tabs, and the pull request's feed is followed only while Checks shows (it polls `gh`).

## Considered options

- **The band above the tab strip, as in 0.2.** It would push the panel's tabs below the chat tabs' row, and following the pull request on every tab would poll `gh` for Workspaces whose Checks nobody is looking at.
- **The band in the title band**, where the design language's §3.2 puts the Workspace's next action. That changes every view's chrome, which is more than the two tabs asked for. It stays open as later work.
- **Restyle sizes and colours only.** The tabs would keep their structure, and the structure is most of what differs from 0.2.

## Consequences

- Every snapshot of the two tabs changes, and the design language's and phase 10's descriptions of them defer to this ADR.
- A file's viewed state is set from the row's hover button, its menu or Toggle Viewed; there is no checkbox to tick at a glance.
- The Changes tab no longer counts viewed files; the dimmed rows show them.
