# The shell (phase 7)

The Main window's frame: the title band, the four regions, how they share
the width, what the centre shows before there is anything to show, and the
keys that move around it. The tokens, type and component states are in
[`../design-language.md`](../design-language.md) (ADR 0119); this note
records only the decisions the shell adds and what the taste review changed.
Phase 7 builds it in `crates/ensemblr-ui` (`title_bar`, `chrome`, `theme`,
`clock`, `snapshots`) and `apps/ensemblr/crates/ensemblr-app` (`ui/main_window`,
`ui/history`, `model/layout`, `state/layout`, `app/window`). Phase 8 replaced
the landing card with the chat tabs.

## Regions

The window keeps the four regions ADR 0116 starts from, inside Concierge's
frame:

- The title band, 36 tall, on the chrome.
- The sidebar, 252 wide by default, on the chrome.
- The content panel, inset 6 from the frame, radius 9, at 0.78. It holds the
  centre and the right panel side by side, split by a one-device-pixel
  hairline, and the dock under both.
- The dock, collapsed to its 28 px tab bar.

The right panel and the dock belong to one Workspace, so they show only
while a Workspace is open. The Board and History take the whole panel.

Widths follow the design language's §3.3, computed in
`model::layout::regions` and tested row by row against that table. The
sidebar and the right panel take turns when the window is narrower than
the sidebar's width plus 849 px: 1101 px at the default 252. Opening one
then closes the other. If both were left open in a wider window and the
window shrinks, the sidebar shows and the right panel waits until there is
room again; the saved layout keeps both open.

In phase 7 the right panel's tabs (All files, Changes, Checks) and the
dock's (Setup, Run, Terminal) show disabled with their reason, and the two
toggles are disabled in the command table. Phases 10 and 9 fill them.

## Title band

Left to right: the traffic lights' reserve on macOS (76 px) or 12 px on
Linux, the sidebar toggle, on Linux the menu button, the Ensemblr mark,
the breadcrumb, then the right panel toggle and, on Linux, the window
controls.

- The breadcrumb is Project / Workspace and the branch in mono. The branch
  leaves below 1280 px and the Project below 1100 px, so the Workspace's
  name keeps its room at the minimum window. On the Board and in History the
  breadcrumb is the view's name. Before a Workspace is open it is the
  product's name.
- The mark is a trunk branching into three worktrees, drawn in ink, 16 px
  (`icons/ensemblr.svg` in `ensemblr-ui`; design language §6 Q8).
- The Linux menu button opens the menu bar's five menus from the command
  table (phase 7 Q12). It is a controlled popover, so Escape and the
  snapshots can open and close it.
- Search and Open in… wait for the command palette (phase 15) and the
  editors list. Create PR waits for phase 10. None of them is in the
  command table yet, so the band leaves them out instead of showing buttons
  that would do nothing.
- `TitleBar` takes the platform as a value, `Chrome`, never from a `cfg`.
  Linux snapshots draw dashed circles where AppKit puts the lights, and
  `title_bar_leaves_the_traffic_lights_alone` checks that the band's first
  control starts at 76 px and is centred on the lights' 18 px line.

## Window

960 × 600 at the least, 1280 × 800 on first launch, centred. The size and
the maximized state are kept in the layout file on every platform, and the
place only on X11 and macOS: Wayland never tells a client where its window
is (ADR 0116). The layout file is written half a second after the last
change, beside itself first and then renamed over the old one, so a crash
leaves the old layout or the new one.

## What the centre shows

| State | Centre |
| --- | --- |
| Connecting | The chat tabs' frame: the strip with flat bars for two tabs, and the composer's box at the bottom of the column with bars for its line and toolbar, so nothing moves when the Workspace's chat lands. No shimmer. (Phase 7 drew the landing card's frame here.) |
| Daemon unreachable | The failed mark and one sentence in the centre: "Can't reach the Ensemblr daemon." Under it: "Ensemblr keeps trying every few seconds.", then Retry, a text button that runs the command table's Retry Connecting. The sidebar shows no second error; its footer names the problem. |
| Other protocol version | The same block: the running daemon is from another version, and how to restart both. Retry is the way back once the user has restarted the daemon, since the app stops trying on its own. |
| Connected, no Projects | The welcome screen (ADR 0128): the dot-matrix wordmark, "Run coding agents side by side, each in its own worktree.", and three cards, Open a project, Open a GitHub project and Quick start, which run the command table's commands. The sidebar says nothing more on this view; on the Board and in History it says "No projects yet." with its own Open project… link. |
| A Workspace selected | Its chat tabs (phase 8, [`timeline.md`](timeline.md)). |
| None selected | The welcome screen, its line "Pick a workspace in the sidebar, or add another project." An archived selection lands here too. |
| Board, History | Their views. |

Phase 7 showed a landing card here, the Workspace's summary while it had
no chat. Phase 8 removed it: a Workspace always has at least one chat tab,
so the card was never on screen once the chat tabs came.

History lists archived Workspaces newest first in a virtualized list, 44 px
rows, at most 880 wide: the name over its Project and branch, the changes
on one right edge, then Restore and Delete, which come from the command
table's archived-row place and run on their row's Workspace. Delete asks
first, and only its dialog's button is red.

Each row starts with a box. A click on the box or anywhere on the row
outside its buttons ticks it, and a row being restored or deleted can't be
ticked. A bar between the title and the first row holds Select all, which
reads "3 selected" once rows are ticked, and Delete 3 at the rows' right
edge: a trash icon and the label in the danger ink on the danger tint, its
edge on the rows' inset. Delete 3 is the one red button at rest, since it
appears once and not on every row. Rows sit a little apart, and a box sits
a stack's gap from its words. No button label ends in "…"; only menu
items do. It asks once: one Workspace gets its row's dialog, more get
"Delete 3 Workspaces?". A tick drops when its row is restored, deleted or
turns busy. Narrowing History to another Project, or Escape, unticks every
row.

Both views work out their words when the summaries' revision or the
selection changes, never in `render`.

## Keys

The shell's own commands, all in the command table:

| Key | Command | What it does |
| --- | --- | --- |
| F6 / ⇧F6 | Next region, Previous region | Moves the keyboard round the shown regions: sidebar, centre, right panel, dock. Each region gets back what had the keyboard there last. |
| Escape | Dismiss | Closes the title band's menu, then a dialog. With nothing open it unticks History's rows when History shows, and otherwise does nothing. Menus, fields and the Board's drag close their own first. |
| ⌘B / Ctrl+B | Toggle sidebar | |
| ⌥⌘B | Toggle right panel | Disabled until phase 10. |
| ⌃\` | Toggle dock | Disabled until phase 9. |

The window keeps one focus handle and takes the keyboard back whenever focus
would fall to nothing, so window-scope menu items never grey out because a
view went away.

## Taste review

The design-taste-frontend skill's app-screen run, adapted to rendered PNGs
(its browser lint and inspector don't apply to a GPUI window). Two rounds
over the shell scenes at every size, light and dark, in both chromes.

| Finding | Fix |
| --- | --- |
| The landing card's actions shared the title's row, so a long Workspace name was cut short at every size below 1440. | The actions moved under the facts. The name takes the whole row and wraps to two lines before it truncates. |
| History's rows were as wide as their contents, so the figures and buttons wandered from row to row, and a long name pushed Delete past the panel's edge. | Rows span the list, the name column flexes and truncates, and the changes sit in a fixed column on one right edge. |
| The loading card was shorter than the card it stands in for once the actions moved. | The skeleton gained the action row, so both are the same height. |

A third round ran after the sidebar, the Board and quitting were merged, on
every scene with the real views and fixtures:

| Finding | Fix |
| --- | --- |
| With no daemon the window said so three times: a block in the sidebar, a block in the centre, and the footer. The two blocks used different icons and words, and each had its own Retry. | The centre keeps the one block, with the failed mark and Retry; the sidebar shows nothing in its list, and the footer still names the problem. |
| With no Project the sidebar and the centre both said "No projects yet." with an Open project… action, and the two buttons were cased differently. | On the Workspace view only the centre says it. Buttons inside views use sentence case ("Open project…", "Copy branch name", "Show on Board"); Title Case stays in the menus. |
| The centre's Retry stretched to the width of its sentence and its label sat in the middle. | Retry is as wide as its label and starts on the sentence's left edge. |
| The landing card's branch ran straight into where it came from: "…-per-change new branch". | A middle dot sets the source apart, as it does the Project. |
| Six red "Delete…" labels down History made red a texture. | Delete… is a neutral ghost like Restore; its confirmation fills red and names the Workspace. |
| The health popover drew Pi, which isn't installed, with the failed triangle, the same mark as Codex, which needs signing in. | A Harness that isn't installed takes the idle ring. Only a problem the user can fix is red. |
| The tray menu ran Open Ensemblr straight into the busy Workspaces, so it read as one more of them. | A line now separates Open Ensemblr from the Workspaces. |
| In the fixtures an idle row said "Running cargo nextest", a finished one asked a question, and a working one was rate limited. | Each fixture's last line now matches its mark. |

Defended, not changed:

- A lone card in the middle of a 2560 × 1440 centre leaves a lot of panel
  around it. The design language gives spare width to the panel, not the
  measure, and the chat and composer fill this space in phase 8.
- History's breadcrumb and its heading both say History. The band names
  where the user is in every view; the heading is the view's title.
- The Mac chrome scenes show Linux key names ("Ctrl+J"). The snapshots
  render on Linux, and the keycaps follow the platform the app runs on, not
  the chrome; the Mac build shows ⌘J.
- At 960 the Board scrolls sideways with Done and Canceled past the edge,
  as the design language's §3.4 table says.

## Open

- The native tray menus show no status mark, so a Workspace that waits
  differs from one that works only by its place at the top and the icon's
  colour.
- The error block has no "last good" time: the summaries carry no time yet.
