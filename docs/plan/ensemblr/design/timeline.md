# The timeline (phase 8)

What a chat tab's timeline shows, row by row, and the cards that take the
composer's place while an agent waits. The tokens, type and component states
are in [`../design-language.md`](../design-language.md) (ADR 0119); this
note records only what the timeline adds and what the taste review changed.
The rows are drawn in `apps/ensemblr/crates/ensemblr-app/src/ui/chat/timeline/row/`,
the approval card in `ui/chat/approval.rs` and the Questions card in `ensemblr_ui::question`, their words in `strings/chat/timeline.rs` and `ensemblr-ui`'s `question.ftl`.

## What the screen answers

A chat tab answers one question: what is this agent doing, and does it need
me? The timeline is the biggest block in the centre, so the answer is read
first, and the newest entry sits at the bottom against the composer. When the
agent waits, the composer's place holds the approval or question card, with the
one blue mark the window allows (needs you).

The face of the screen is the tool ledger. An agent's work is mostly tool
calls, so each call is one 28 px line: the tool's icon, the verb in ink, what
it acted on in mono, and the duration flush right in tabular figures. A run of
calls stacks with no gap between lines, so durations form one right edge
down the column, like the lines of a ledger. Colour appears only where a call
failed (the triangle) or an agent waits (the diamond). A finished call carries
no mark: fifty green checks would be noise.

## The column

- At most 720 wide, centred, 24 from the centre's edges; the composer and
  the cards match it. A short session sits at the bottom (bottom-aligned list).
- 12 between entries of different kinds, none inside a run of one-line rows
  (tool calls, thinking, resolved approvals, answers, the task list's
  title), and 24 above each prompt, so turns read as blocks.
- Text is 14/20 (the `read` step); one-line rows are 13 for words and 12 in
  mono for paths and commands (`mono.small`); durations and counts are 12 in
  tabular figures.

## Rows

| Entry | Shown |
| --- | --- |
| Prompt | Verbatim, on the sunken step (`rounded_lg`, 10 × 14 padding). Stored text sits in a strip of small cards above the text, each with its name and two lines of preview. The message's inline attachments are chips in the text where their tokens sat, as in the composer (icon and name, on the line, `rounded_full`, a click opens the file); one Show more hides, or one in a pasted block, follows under the text as a chip (icon and name, 22 tall, `rounded_full`). Past 16 lines the text is cut at a line and Show more follows; it shows only when something is hidden. Branch from here is a ghost icon button at the block's top right, shown when the Harness can branch. A prompt sent into a running turn says so under the block. |
| Pending prompt | The same block, its meta line saying it is being sent. |
| Answer | Markdown on the panel with no frame, tables through the shared table plugin. Text the turn was stopped in ends with "Stopped before it finished." in secondary. |
| Thinking | One line, "Thought for 12s"; expanded, its text in secondary under the line, indented to the label. While it streams, the working mark and the last sentence. |
| Tool call | The ledger line above. Expanded: the call's input (the command for Bash, a compact −/+ for Edit and Write, pretty JSON otherwise) and the first 2 KB of its output on the sunken step, indented to the verb; a note says when the output was cut. While the input streams, its last 200 characters in mono under the line and the working mark in the duration's place. A call with no result in a turn that ended says Stopped. |
| Subagent | A card on the surface step: mark, what it was asked, its kind, "14 steps · 2m 11s", chevron. Subagents started together share one card frame, split by hairlines. Opened, its steps as ledger lines, then its result as Markdown. A finished Subagent's mark is the check in ink, not green. |
| Task list | One line, "Tasks · 3 of 7 done". Open while its turn runs, with each task's mark: a ring to do, the working mark under way (its active form in 500), the ink check done (its text in secondary). |
| Approval, resolved | One line: the shield, the outcome word in ink ("Allowed", "Allowed for this session", "Denied", "Withdrawn"), the tool and its target. While it waits, the diamond and "Waiting for you" in the needs colour. |
| Question, answered | One line per Question, the answer directly after the question; declined Questions say so in one line. While they wait, the diamond. |
| Notice | A centred line of 12 px secondary text between two hairlines: context compacted, a message queued because the turn couldn't take it. |
| Failure | The triangle, one sentence in 14/500, a second line in secondary saying what happens next, and only the recoveries that failure earns (`model::chat::failure`), as small outline buttons. A rate limit counts down to its reset in tabular figures, ticking once a second only while the row is on screen. Signed out gives the command to sign in as text. A stopped turn is a notice ("You stopped the turn"), not a failure. A tool refused in Read only offers the Permission mode menu on the row. The row is announced as an alert. |
| Older entries loading | Three flat bars at a tool line's height, no shimmer. |

Collapse all (⌃O) flips every tool call. Thinking, Subagent cards and a
finished turn's task list keep their own toggles, collapsed by default.

## The cards in the composer's place

Both are Concierge's attention card (`rounded_xl`, border, surface,
`shadow_sm`) with the diamond, at the composer's width.

- **Approval.** "Claude Code wants to run Bash", "1 of 2" at the right in
  tabular figures, why the Workspace asks, the call's input in mono on the
  sunken step (at most 120 tall), then Deny, Allow for this session and Allow
  (the primary), right-aligned. Requests come one at a time.
- **Questions.** Concierge's card and keys: the steps across the top when
  there is more than one Question, the Question in 14/600, its options with a
  leading cell (the number, filled with a check once picked; a checkbox when
  several may be picked), Something else… as a field, the note once opened,
  then Decline, Back and the button that goes on. The row the keyboard is on
  takes the 7% ink fill and an ink edge, never a colour.

## Taste review

The design-taste-frontend skill's app-screen run, on an HTML mock of these
rows in the design language's tokens, at 960, 1280, 1440, 1920 and 2560 wide,
light on the Mac chrome and dark on the Linux chrome, five scenes (every kind,
failures, a live turn with Subagents, the approval card, the question card).

| Finding | Fix |
| --- | --- |
| FAIL `button-fx`: Jump to latest carried a drop shadow | An opaque pill with a control-colour edge and no shadow |
| FAIL `emoji`: a check glyph in the question card's cells | The check is an icon |
| By eye: an answered Question's answer sat at the far right of a 720 line, apart from its question | The answer follows the question directly |
| By eye: the approval card hinted Esc to deny | Escape never takes a decision (design language §4.3), and a card that appears while the user types could take a stray Enter, so the card answers only by its buttons |
| By eye: the clamp's fade would be a gradient | The text is cut at a line and Show more follows |
| By eye: a check on every finished tool call turned the ledger green | Only failed and running calls carry a mark |
| WARN `no-data-hue` | Defended: the timeline has no chart; hue appears only on status |
| WARN `tiny-text` | Defended: paths, commands and durations are the design language's 12 px `mono.small` and `small` steps |
| WARN `hero-void`, `panel-void` at 1920 and 2560 | Defended: a short session sits at the bottom against the composer (design language §3.1) |

Round 2: 0 FAIL at every size in both themes.

The GPUI rows were then rendered in the snapshot harness (scenes T1 to T8
and A1 to A3, five sizes, light and dark, both chromes) and read by eye:

| Finding | Fix |
| --- | --- |
| A chevron at the end of every ledger line made a column of them | The chevron shows while the line is open or the pointer is over it |
| Stored text's preview wrapped inside its card and ran to three lines | Each of its two lines is cut on its own |
| A call under 0.1 s read "0.0s" | It reads "<0.1s" |
| A running shell call repeated its command in the streamed input under its line | The streamed input shows only for tools whose line doesn't carry it |
| The live row sat 12 below the ledger line above it | It stacks flush when it starts with a line |
| "It works in Virtualize the sidebar…'s worktree, on you/…" wrapped the branch mid-path | "It works on" and the branch in mono, cut to one line |
| The Permission mode button's chevron sat before its label | The button's own dropdown caret, after the label |
| "Something else…" and the note sat 8 px right of the option labels | The fields drop their own padding, as Concierge's do |
| A Subagent's result started 4 px right of its steps' verbs | It starts on the verbs' edge |
