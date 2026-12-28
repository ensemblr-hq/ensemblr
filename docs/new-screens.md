# New screens

A suggested way to build or rework a screen, dialog or pane in Concierge or
Ensemblr, for a person or an agent. It isn't a gate. Do the steps in order.

1. **Give the look its own pass**, apart from building the feature. An agent
   gets a separate design Session: a model that is good at visual design, one
   screen, told what must not change (buttons, other screens), with a
   screenshot or render attached.
2. **Say what is wrong before saying what to do.**
3. **Describe a structure, not pixels.** A sentence or two for the
   consequence, then one quiet bordered block for the secondary case, with a
   heading and a single muted line. Group by kind, never by item: icon, name
   and items, the step once in muted text. Leave out empty groups, and the
   block when nothing is in it.
4. **Read the rules first:** [the design language](plan/ensemblr/design-language.md)
   for Ensemblr's type, spacing and radii, [GPUI quirks](gpui.md), and GPUI
   Kit's design guides. Look at two or three existing dialogs and build from
   their parts (`ensemblr_ui`'s `settings_parts::{card, note}`, `space`,
   `type_ramp`). Add no component or animation. A dialog is a view that
   implements `ensemblr_ui::dialog::Dialog`; its module draws the title,
   Cancel and the button, so the view draws only its body (ADR 0266).
5. **Render it in snapshot scenes:** a normal one with several items and a
   `-long` one (eight accounts, long names). Render only those, with
   `ENSEMBLR_SCENES=<prefix> just ui-snapshots-fast ensemblr` (for Concierge,
   `CONCIERGE_SCENES=<names> just ui-snapshots-fast concierge`).
6. **Iterate on crops.** Crop the dialog out of every shot and tile the crops,
   so you judge all sizes and themes side by side.
7. **Stress it:** smallest window, 2560x1440, light and dark, and German,
   Russian and Greek (`UI_SNAPSHOTS_LANGUAGE=de`, then `ru` and `el`; each
   renders into a folder of its own). Clamp long list rows to two lines with
   "…", and shorten a text that leaves one word alone on a line.
8. **Say a thing once.** A line that shows up in three sections belongs in the
   one place that covers them.
9. **Check the final images and every sentence.** Whoever signs the work off
   opens the images themselves and checks that the text matches what the code
   does.

## Before and after

Ensemblr's dialog for removing a Machine from the Fleet
(`apps/ensemblr/crates/ensemblr-app/src/ui/fleet/remove.rs`).

Before, it had eight lines of equal weight, one per account. It had no
hierarchy, repeated one instruction for each account, had lines such as
"Linear, Acme:" that read like a log, and mixed "what happens now" with "what
if the Machine is lost".

After, the consequence comes first. The lost-Machine case sits in its own
block, grouped by kind, with each step said once.

The checks above also caught text starting at a different x in each row, icons
about 2 px too high, a block heading as heavy as its rows, and a first draft
that said a removed Machine keeps its copies, which it doesn't.
