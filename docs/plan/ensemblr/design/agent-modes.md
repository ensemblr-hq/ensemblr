# Plan Mode, AFK, the plan's review and the compute queue (phase 11)

What the composer, the chat tabs, the timeline and the sidebar show for the
two per-chat modes, a plan waiting for review and the compute queue. Tokens,
type and component states are in [`../design-language.md`](../design-language.md)
(ADR 0119); this note records what phase 11 adds and what the taste review
changed. The views are in `apps/ensemblr/crates/ensemblr-app/src/ui/agent/modes.rs`
and `ui/agent/modes/`, their words in `strings/agent/modes.rs`, the scenes in
`ui/snapshots/agent/modes.rs`.

## What each view answers

- The toggles: is this chat planning, or working without me? Read at a glance
  from the composer's toolbar, where the user decides it.
- The review bar: a plan waits; what can I do about it? The plan's title, the
  diamond, and the three decisions, with Approve as the one primary.
- The Plan card: what does the plan say? The plan itself, cut to twelve lines.
- The queue panel: which heavy jobs hold the machine, and in what order?

## Toggles

- Two ghost buttons after the model picker, "Plan" and "AFK", 13 px labels.
  Selected is the secondary fill (DL §4.1, toggles), never a colour.
- Their state comes from the open tab's `SessionSummary.modes`, or a draft
  tab's draft. The daemon decides that the two can't both be on; the app
  shows what it answered.
- Tooltips name the behaviour and the chord: "Plan Mode: reads and plans.
  Nothing is written until you approve. (Alt+Shift+P)". The chord is read
  from the command table, so the tooltip and the binding can't drift apart.

## AFK's look

AFK never uses blue, which means Needs you (Q20).

- Chat tab: a neutral tint, ink at 5% over the tab's ground. Once the tab
  settles, Lucide's keyboard-off glyph (12 px, the idle grey) replaces the
  idle ring. Working, Needs you, Failed and Finished keep their own marks.
- Composer: the border takes the secondary grey instead of the input border.
  GPUI draws dashed borders (`Styled::border_dashed`, as the Board's drag
  placeholder does), but the phase 11 seam `modes::border` returns only a
  colour, so the dash needs a one-line change in the composer (below). Until
  then the selected AFK toggle is the pill the plan names as the fallback.

## The review bar

The composer's header while the Session is `AwaitingPlanReview`. It uses the
attention card's shape (`rounded_xl`, border, surface, `shadow_sm`) at the
composer's width.

- Line 1: the Needs-you diamond, "Plan ready for review · <title>" in 13/500,
  Open plan as a ghost button at the right.
- Line 2: "Sending waits for your decision. What you write goes with
  Approve." in 12 secondary, then Hand off (outline, a menu: Same model, then
  the catalogue by provider), Refine (outline) and Approve (primary). The
  line wraps before anything is cut at the minimum window.
- Approve carries the draft as the turn's text; the field empties once the
  daemon accepts it.
- While the user refines: one 28 px line on the sunken step, a pencil and
  "Refining the plan; send your changes" in 12 secondary.

## The Plan card and the decision

- A `rounded_lg` card on the surface step: the title in 14/600 with
  "Revision 2" right in 12 secondary tabular figures, the file's path in a
  `rounded_full` chip in `mono.small`, then the plan as Markdown at 14/20,
  its own headings at 14 in bold so none outranks the card's title.
- A plan longer than twelve lines is cut, with Show more under it. The cut
  never ends on a heading. A first heading that repeats the title is dropped,
  since the card names the plan already.
- The decision is a notice: a centred 12 px secondary line between two
  hairlines ("You approved the plan"), the shape of the timeline's other
  notices.

## The compute queue panel

In the sidebar, above the footer, absent while the queue is empty.

- Header, 28: "Compute queue" in 12/500 secondary, the count in a neutral
  pill at the right.
- Rows, 44, in a `uniform_list`, at most four before it scrolls. Line 1: the
  Working mark for a running job or the idle ring for a queued one, then the
  label in 13/500. Line 2, indented to the label: the Workspace in 12
  secondary, and the running clock (`1:42`, ink: the Working mark already
  says that the job runs) or "Queued #2" (secondary) in tabular figures on one
  right edge across the rows. Rows are 4 px apart so the hover fill of one
  never touches the next.
- Actions in two fixed 22 px slots: Start now while a job waits, or Open log
  once it runs (the log is made when it starts), then Cancel. Each is an icon
  with a tooltip, and the figures keep their edge.
- Running jobs order first, then queued ones by place. The clock moves once
  a second only while the panel is drawn and the clock runs.

### The job card

Resting on a row opens the job's card after the tooltip delay (500 ms). It is
a raised card of the tooltip's surface, 360 wide, placed 8 px to the right of
the row with its top on the row's top, or its bottom on the row's bottom near
the window's foot (`ensemblr_ui::tooltip::place_beside`). Where it doesn't fit
beside the row it goes just above the queue panel, its bottom 8 px over the
panel's top edge, so it covers neither the "Compute queue" header nor the
rows; where that doesn't fit either, under the row, else over it, never over
the row's own actions. Moving the pointer to another row moves the card at
once; leaving the row and the card closes it after 160 ms.

It stays open while the pointer is on its row, on it, or in the 8 px between:
the card carries an invisible halo of that width that counts as the card for
the pointer. Above the panel the halo stretches down to the first row, over
the header, so the pointer crossing to the card keeps it open; the rows between
that row and the panel's top are then its corridor, and the pointer has to rest
on one for the 500 ms before the card moves to it. The command is in it, so its
Copy icon can be pressed. The card closes when its job leaves the queue. The
card marks itself drawn each frame it is on screen, and one that has not been
drawn for a poll (1.5 s) closes and forgets the pointer: that covers the
sidebar hidden, a full-window overlay and the row scrolled out of the list. Resting on one of the row's
actions (Start now, Open log, Cancel) shows that action's own tip and nothing
else: a card that is open closes when the tip would show, and none opens.

While the card is open its row takes the sidebar's selected fill (stronger
than the hover fill, so it reads in the dark theme) and shows its actions,
pointer on the row, on the card or between. A row under the pointer, or with
its card open, hides its state text (`Queued #2`, the clock), which the
actions would otherwise cut.

Top to bottom, in one column of 12 px padding and 12 px between the parts:

1. **The command**, whole, in the command box across the card's content width,
   its Copy icon at the right edge (mono, cut with an ellipsis after eight
   lines; Copy puts the command on the clipboard exactly as it was queued).
2. **The status**, one line with no label, in medium weight and tabular
   figures. A running job: `1:42 of 3:30` (how long it has run, of the
   typical duration) with a 4 px bar under it; past the typical duration the
   line reads `1:42 of 1:05 · 0:37 over`, in the warning colour with a full
   warning bar. With no typical duration it reads `Running for 1:42` and
   there is no bar. A queued job: `#2 in line · waiting 2:10`, and `· usually
   3:30` after it where the command has a typical duration. While the detail
   is on its way a running job's bar is held as a quiet bar of the same
   placeholder as the other pending facts, at the bar's height, so the card
   doesn't grow when the typical duration arrives and an empty track never
   reads as 0%. The unfilled bar
   is the ink at 10%, the neutral fill the ink at 55%, so it reads in both
   themes.
3. **Who and when**, as quiet label and value rows (12, labels secondary, 96
   wide): Queued by (the chat's name, or "You"); Queued (the clock time, and
   for a running job `· waited 3:18`).
4. **Where**, after a 12 px gap: Workspace (with its Machine where the app has
   several; at most two lines, then an ellipsis); Runs in (`cq-card ›
   apps/ensemblr`: the Child worktree, then the folder, only when it isn't
   the Workspace's own root); Log (the path, while it runs).
5. **Earlier runs of the command**, after a 12 px gap: Last run, a dot (green
   passed, red failed, grey cancelled or killed by a signal) and `Passed in
   3:24 · 47 min ago`; or `No earlier runs`, in the muted ink, when the daemon answered that the
   command never ran. A detail that never came leaves the line out.
6. **Usage**, running jobs only, after a 12 px gap: `386% CPU · 1.5 GB · 7
   processes`. CPU is left out until a second reading exists.

A fact that is unknown or doesn't apply is left out, not shown as "-". The
facts of items 2 (the bar), 4 (Runs in), 5 and 6 come from the daemon's
`job_detail` a moment after the card opens. Until then the rows of the history
and the usage that this job will have show their label and a quiet bar for the
value, so the card doesn't shift when they arrive (Runs in can't be held: only
the answer says whether the job runs outside the Workspace's root); after 2 s
with no answer the bars go and the card shows what the row knows. Numbers are tabular. The panel's clock ticks every second while a job runs
or a card is open, so a queued card's wait moves too. Every word is in
the catalogue in all eleven languages.

## Taste review

`design-taste-frontend`'s app-screen run, adapted to GPUI: no browser
inspector runs on native views, so the house rules and the seven critique
questions were applied to the snapshots at 960×600 and 2560×1440, light and
dark, both chromes.

| Finding | Fix |
| --- | --- |
| The Plan card repeated its title: the card's title, then the plan's own `#` heading at 36 px | The first heading is dropped when it repeats the title |
| A cut plan could end on a heading with nothing under it ("Risks", then Show more) | The cut drops a trailing heading |
| The plan's `## Steps` drew at about 24 px under a 13 px card title, so the hierarchy ran upside down | The card's Markdown draws its headings at the body's 14 px in bold, and the title moved to 14/600 |
| Blank slots: the card's list icon, the queue's Cancel and the AFK glyph were missing from the icon bundle | No icon on the card; Cancel uses the bundled close icon; keyboard-off is embedded from Lucide (ISC), as `ui/sidebar/nav.rs` does with `history` |
| Queue figures ragged: "Running 1:42" and "Queued #1" ended at different x, because Start now is missing on a running row | Fixed action slots, the state flush right in its own column |
| Queue rows had no shape cue for running against waiting | The Working mark and the idle ring, the app's own marks |
| The queue ran straight on from the Workspace list | 4 px above the header; the header reads as a section, as Pinned and the projects do |
| Integration (phases 11 and 15): a Workspace's name in a queue row was cut to nine characters, beside three action slots, one of them Open log on a queued job that has no log yet | Two slots: Open log only once the job runs, Start now only while it waits |
| Two primaries: Approve, and Send once the draft holds text | Open: Send should go disabled while a plan waits (phase 8's toolbar, lead's call) |
| AFK's composer border is a grey line, not the dash the plan asks for | Open: the dash needs the seam to return more than a colour |

## Open for the lead

- The composer's `Facts` don't carry the modes or the plan, so it doesn't
  redraw when only those change. `state::agent::modes::ModesWatch` notifies it
  meanwhile; adding `ComposerModes` to `Facts` lets the watch go.
- A dashed AFK border: `.when(afk, Styled::border_dashed)` in
  `ui/chat/composer.rs`, beside the existing `modes::border` call.
- Open log (and Open plan as a file) should open phase 10's code surface
  (`ReviewState::open` with `Preview::File`). No phase 11 view can reach a
  `ReviewState` in this base, so Open log names the file in a toast, and Open
  plan opens the Plan card in the timeline.
