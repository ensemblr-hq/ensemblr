# Board columns and issue states share one set of marks

The Board's column headers had no mark, and the Linear view drew an issue's state in its own shapes: a circle with a dot for started, muted except in the text's colour. Ensemblr 0.2 led each column with a mark: a dashed circle for Backlog, an amber ring for In progress, a green checked circle for In review, a grey checked circle for Done and a grey slashed circle for Canceled. The owner asked for those marks on the Board's columns, and for issues to wear the mark of the column they would sit in. They also asked the Linear view to filter by Linear's own state names, which the cache didn't keep.

## Decision

**One set of marks for columns and issue states**, `ensemblr_ui::status_mark::IssueShape`, drawn by `issue_mark`:

| Column or state | Icon | Colour |
| --- | --- | --- |
| Backlog; Linear's `backlog` | dashed circle | muted |
| Linear's `triage` (no column) | dashed circle round a dot | muted |
| Linear's `unstarted`, a GitHub issue (no column) | circle round a dot | muted |
| In progress; Linear's `started` | circle | attention yellow |
| In review; a `started` state whose name says review | checked circle | green |
| Done; Linear's `completed` | checked circle | muted |
| Canceled; Linear's `canceled` | slashed circle | muted |

The well headers, the narrow Board's column picker, the Backlog's Linear issue cards, and the Linear view's rows and detail all draw these. The app maps a column or an issue to its shape in `model::issue_mark`.

**This amends ADR 0138 for these marks only.** In progress takes attention yellow and In review takes the palette's green, as Ensemblr 0.2's columns did; ADR 0138 kept green off finished marks and yellow for needs you. Both come from the shared tokens, so the colour-blind palettes move them as they move every other mark. Agent, Task and Workspace marks keep ADR 0138's colours.

**In review and Done share the checked circle.** The column's name beside it, or the state's name in the row's tooltip, tells them apart, so colour is never the only cue. Every other state keeps an icon of its own.

**Linear has no review type.** Its "In Review" is a `started` state. An issue whose state is `started` and whose name contains "review", in any case, takes In review's mark; any other `started` state takes In progress's.

**The cache keeps each issue's state name.** `linear_issues` gains `state_name` (the store's `LOCAL_V13`), and `TrackerIssue` carries it. A row cached before has an empty name until its next sync, and goes by its workflow type's name until then. The control port's issue list now reports the real name.

## Considered options

- **Filter the Linear view by workflow type.** No cache change, but "In Progress" and "In Review" are both `started`, so it couldn't separate the two states the filter is mostly for.
- **Keep Todo as an empty circle.** It would differ from In progress by colour alone, which ADR 0138 rules out. Todo takes the circle round a dot that started issues wore before.
- **A new orange token for In progress.** Closer to Ensemblr 0.2's amber, but every palette and contrast check would need a new hue. Attention yellow is already tested in all of them.

## Consequences

- An in-progress issue's yellow ring and a needs-you bell share a colour. Their shapes differ, and the bell stays the only mark that means an agent is waiting.
- A team that names its review state without the word "review" sees it as In progress.
