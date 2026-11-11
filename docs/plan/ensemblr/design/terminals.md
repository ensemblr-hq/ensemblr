# The dock and its terminals (phase 9)

What the dock shows, tab by tab, and how a terminal draws. The tokens, type
and component states are in [`../design-language.md`](../design-language.md)
(ADR 0119); this note records only what the dock adds and what the taste
review changed. The dock is drawn in
`apps/ensemblr/crates/ensemblr-app/src/ui/dock/`, the terminal in
`ui/terminal/`, their words in `strings/terminals.rs`.

## What the dock answers

The dock answers two questions: is my script, server or shell doing what I
expect, and does it need me? The output is the biggest block, so the first
question is read there. The mark on each tab answers the second without
opening anything: a script waiting at a password prompt shows the needs-you
diamond, the one blue mark the window allows.

The run script is the dock's face. Its tab carries the icon its
`.ensemblr/settings.toml` names (one of the 57 from 0.2, all bundled), and
once the script prints an address it listens on, the bar offers
Open :PORT beside its run button. Starting or stopping the dev server, the
job done most often, is one click on that run button or one chord.

## The bar

- 28 px, inside the content panel, spanning the centre and the right panel.
  Collapsed, the bar is all of the dock; open, it sits on top of the pane.
- Each tab is a 24 px pill with its 12 px mark and label: Setup, Run, then
  each Shell. The open tab's label is ink over a 2 px ink
  underline, the others secondary.
- A Shell's tab is named for the program in its foreground while one runs
  there (`bun`, `vim`, `timeout`), as a terminal app names it, and is
  "Terminal", "Terminal 2" and on otherwise, numbered by its place among the
  Shells, so the numbers close up when one closes. The title the program
  set reads in the tab's tooltip.
- The open tab's close button shows while the dock is open, the others' on
  hover. The collapsed bar shows none, since a stray click there would end a
  Shell.
- The dock's toggle sits at the bar's start and New Terminal right after
  the last tab. At the bar's end, Open :PORT while the run script listens,
  then the run button, both outlined at the bar's 24 px.
- Dragging the dock's top edge under half its least height collapses it;
  the height it had is kept for when it opens.
- A running run script or Shell shows the idle ring, not
  the working arc. Nothing on it is the user's to read, and an arc that
  turns as long as a dev server stays up redraws the window eight times a
  second, 1.5% of a core in the bench. Setup keeps the arc while it runs:
  it ends, and the user waits for it.
- Before a Workspace's detail arrives, the bar shows Setup, Run and Terminal,
  idle, so it never flashes empty.

## Script panes

- A header is as tall as the bar. It names the script, then its state in
  muted words ("Running", "Exited with code 1", "Waiting for a password"),
  in the failed hue when it failed, with the command in mono after it. The
  Setup header ends with Run setup script or Stop, at the bar's 24 px. The
  Run header ends with nothing: Run, Stop, Open :PORT and the other scripts
  are the bar's. The header repeats no mark; the tab has it.
- The output sits on the terminal's sunken ground and takes no keys and no
  focus.
- With nothing set in `.ensemblr/settings.toml`, the pane keeps its frame
  with one sentence and one action, which stays disabled with its reason
  until Settings arrive (phase 15).
- A script waiting at a password prompt shows a masked field over the top of
  its pane, on a strip of the terminal's own ground so no output peeks above
  it. It repeats the prompt, sends on Enter, and never takes the keyboard by
  itself, so a chat draft can't land in `sudo`. The value is never stored
  (0.2 ADR 0078).

## Shells

- A Shell restored after a daemon restart says "Restored from the previous
  session" above the daemon's dim rule, its old scrollback as history over a
  fresh prompt.
- A Shell whose program exits closes its tab, as a terminal app's does.
  One that couldn't start keeps its tab and says why, with Restart and
  Close.

## The terminal

- The ground is the theme's sunken surface and the text its ink. Colours 0
  to 15 are tuned to 4.5:1 on that ground in each mode (dark mode's black
  excepted, since programs use it as a ground); red and green come from the
  colour-blind set; 16 to 231 are the xterm cube and 232 to 255 the greys.
- Only the visible grid is drawn. Each run is shaped once at a fixed advance
  per cell through GPUI's line layout cache, and grounds merge per run on
  whole device pixels. The cursor is solid with focus and hollow without.
- A terminal subscribes only while it is on screen and drops its rows when
  it leaves, so a hidden terminal costs the app nothing.
- Every left edge in the dock is at 12 px: the marks, the headers, the
  sentences and the grid.

## What the taste review changed

1. Scenes showed an empty terminal pane, because the offline state never
   switched; they show output now.
2. A hidden close button left a gap after the open tab; the close shows on
   the open tab while the dock is open.
3. A sliver of the first output row showed above the password card; the
   card sits on a strip of the terminal's ground.
4. Script headers repeated their tab's mark, so the password state showed
   three diamonds; the headers say the state in words.
5. Left edges drifted between 10 and 13 px; all are at 12.
6. The dock redrew on every summary while agents streamed; it redraws only
   when its dock or its tab changes (ADR 0108).
7. The bar was empty before a detail arrived; it shows the three idle tabs.

On the integrated tree, with phases 8 and 10 beside it, the dock needed no
further change: its bar keeps its 28 px under the chat and over the right
panel at every size, and Attach Selection to Chat puts the selection in the
open chat tab's tray. The scenes are in `just ui-snapshots` as `dock-*`.
