# The questionnaire (phase 12)

What the question card shows when an agent calls `ensemblr_ask_user_question`.
The card is phase 8's (see [`timeline.md`](timeline.md), "The cards in the
composer's place"); tokens and component states are in
[`../design-language.md`](../design-language.md) (ADR 0119). This note records
what the control layer's limits ask of the card and what the taste review
changed. The card is drawn in
`apps/ensemblr/crates/ensemblr-app/src/ui/chat/attention/question.rs`, its words
are in `strings/chat/timeline.rs`, and the scenes are in `ui/snapshots/questions.rs`.

## What the card answers

What does the agent need me to decide, and what are my choices? The daemon puts
the questionnaire in the Session's question slot, so it reaches the app as a
`PendingQuestion`, the same shape Claude Code's own `AskUserQuestion` has. The
card renders it in place of the composer with the one blue mark the window
allows (needs you). The card doesn't say which tool asked.

The control layer sets the limits the card has to hold: one to four Questions,
two to six options each, a label of up to 80 characters (longer is refused) and
a header trimmed at 64. With "Something else…" a Question can show seven rows.

## The card at its limits

- **Steps.** With more than one Question, the steps run across the top and the
  review comes last. A step's label is the Question's header. Four headers of 64
  characters no longer fit beside each other, so each step shrinks to share the
  strip (at most 160 wide, at least 48) and cuts its label with an ellipsis. The
  review's step stays whole. A step's accessible name is the whole header, and
  its tooltip is the Question itself, which also says what a cut header left out.
- **The body scrolls.** At the minimum window the card keeps 200 px for the
  timeline, so six options with descriptions and "Something else" don't fit, and
  the body scrolls. When the keyboard moves to a row below the fold, the body
  scrolls just far enough to show it. Moving to another step starts at the
  step's top. The scrollbar is the theme's, shown while scrolling, as on the
  approval card's input.
- **Labels.** An 80-character label fits on one line in the 720 column and wraps
  under the minimum. It is never cut, because cutting a label would change the
  choice.

## Taste review

`design-taste-frontend`'s app-screen run, adapted to GPUI: no browser inspector
runs on native views, so the house rules and the seven critique questions were
applied to the snapshots by eye. Five scenes (one Question with two options, the
second of four, a multi-select with two picked, the review, and the limits) at
960×600, 1280×800, 1440×900, 1920×1080 and 2560×1440, light and dark, both
chromes, each rendered twice and byte-compared.

| Finding | Fix |
| --- | --- |
| Four 64-character headers: the first filled the step strip, the second was cut mid-word with no ellipsis, and the last two and Review were off the strip with no sign they existed | Steps shrink to share the strip and cut with an ellipsis; Review stays whole; the full header is the accessible name and the Question is the tooltip |
| With six options at 960×600, the keyboard could move to a row below the fold and the lit row disappeared | The body scrolls the keyboard's row into view, and back to the top on a new step |
| An empty checkbox's edge was the input border, under 3:1 against the card in both themes, and in dark it all but vanished. It is the only mark of a choice not yet picked | Unpicked checkboxes take the secondary grey edge; the numbered cells of a single-choice Question keep the input border, since their number carries the mark |
| WARN, by eye: at 960×600 a long questionnaire's last visible row is cut at the footer | Defended: the body is a scroll area, as the timeline above it is; the cut row is the cue, the scrollbar shows while scrolling, and the keyboard follows its row |
| WARN, by eye: the option numbers in mono | Defended: they are the keys that pick each option (design language §2.7, keycaps are mono) |

Questions 1 to 7 of the run, on the final snapshots: the Question is the
largest text in the card and is read first, after the header; the card shares
the timeline's column edges at every size; colour appears only on the needs-you
diamond and the near-black primary; "1 of 4", "2 of 4 answered" and the key
hints agree with the rows shown; nothing is a chart.

`just ui-snapshots` renders the scenes into `target/ui-snapshots/ensemblr/`
(`ENSEMBLR_SCENES=questionnaire-` renders only these).

## Open

- The timeline's "Waiting for your answer" row names only the first Question of
  a questionnaire. With four it could say how many (phase 8's row, not changed
  here).
