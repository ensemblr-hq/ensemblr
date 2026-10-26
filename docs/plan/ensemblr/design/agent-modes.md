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
  secondary, and "Running 1:42" (ink) or "Queued #2" (secondary) in tabular
  figures on one right edge across the rows.
- Actions in two fixed 22 px slots: Start now while a job waits, or Open log
  once it runs (the log is made when it starts), then Cancel. Each is an icon
  with a tooltip, and the figures keep their edge.
- Running jobs order first, then queued ones by place. The clock moves once
  a second only while the panel is drawn and the clock runs.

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
