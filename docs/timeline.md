# One timeline for Concierge and Ensemblr

What a chat's timeline shows, entry by entry, for both apps. It is built once in
`crates/ensemblr-ui` as `timeline`: a plain view-model each app maps its own
events into, and the components that draw it. Concierge moves onto it now,
and Ensemblr in climb 4, without redesigning anything.

Where the two apps differed, each piece below names the version kept and why.
The starting point is Ensemblr's design note
(`docs/plan/ensemblr/design/timeline.md`), Concierge's Task view as it stands
after climb 3's round 30, and T3 Code's thread views.

## What the screen answers

A timeline answers one question: what did the agent do, and does it need me?
The work is mostly tool calls, so a call is one quiet line. What needs the
user stands out, and nothing else does. A finished turn reads as its prompt, one line
for the work, then the answer.

## The column

- The reading column is 720 wide at most, centred, with the history's 24 px
  gutters on either side. The composer and the cards match it. Wide tables
  grow into the gutters (ADR 0130). Both apps already use this column.
- Spacing comes from the shared scale (`ensemblr_ui::space`):
  - 24 above each prompt, so turns read as blocks (Ensemblr).
  - 12 between entries of different kinds (both apps).
  - 0 inside a run of one-line entries: tool calls, thinking, resolved
    approvals, answered Questions, a turn's work line. Their lines stack
    flush, and their durations form one right edge (Ensemblr's ledger).
- Type comes from the shared ramp (`ensemblr_ui::type_ramp`):
  - Answers set in `READING` (15/24).
  - One-line entries set their words in `BODY` (13/20), and paths and
    commands in mono at `SMALL` (12/18).
  - Durations and counts set in `SMALL`, in tabular figures.
  - Concierge's answers already read at 15/24. Ensemblr's 14/20 moves up in
    climb 4, so that both apps read answers the same.

## Entries

| Entry | Kept from | Shown |
| --- | --- | --- |
| Prompt | Concierge, T3 Code | The user's words verbatim, in a bubble on the sunken step, right-aligned, at most 80% of the column. Stored text sits as small cards above it, and attachments as chips under it (Ensemblr). Past 16 lines it is cut at a line with Show more, which shows only when something is hidden (Ensemblr). Branch from here is a ghost icon at the bubble's top left when the Harness can branch. A prompt not yet recorded says "Sending…" under it. |
| Answer | both | Markdown with no frame, in the shared renderer. Tables wrap before they scroll and grow into the gutters. Code blocks carry the language tag and a Copy button. Text a stop cut short ends with "Stopped before it finished." in secondary. |
| Thinking | Ensemblr | One line: "Thought for 12s". One click opens its text in secondary, indented to the label. While it streams: the working mark and its last sentence. |
| Tool call | Ensemblr | One 28 px line: the kind's icon, the verb in ink, the target in mono, the duration flush right. Running shows the working mark in the duration's place. Failed shows the triangle and the duration. Done carries no mark. The chevron shows only on hover or while open. One click opens the input and the first 2 KB of output on the sunken step, indented to the verb. The input is the command for a shell call, a compact −/+ diff for an edit or a write, the URL or query for web, and pretty JSON for MCP and anything else. Awaiting approval shows the diamond in the needs colour and "Waiting for you". |
| Sub-agent | Ensemblr | A card on the surface step: its mark, what it was asked, its kind, "14 steps · 2m 11s", and a chevron. Sub-agents started together share one frame, split by hairlines. Opened, it shows its steps as ledger lines, then its result as Markdown. A finished one's mark is the check in ink, not green. |
| Task list | Ensemblr | One line: "Tasks · 3 of 7 done". It stays open while its turn runs, and folds to the line when the turn ends. |
| Approval card | both | The attention card (`rounded_xl`, border, surface, `shadow_sm`, an accent edge): the call in words ("Claude wants to run a command"), why it asks, the call's input in mono on the sunken step, then Details on the left and Deny, the lasting allow and the one-time allow on the right. |
| Question card | Concierge | The card with its steps, options, Something else…, a note, a preview, then Decline, Back and the button that goes on. The row the keyboard is on takes the ink fill and edge. |
| Approval or Question, resolved | Ensemblr | One line: the shield or the question mark, the outcome word in ink ("Allowed", "Denied", "Withdrawn"), and the tool and target, or the answer straight after the Question. |
| Changes | both | What a turn made or changed, under its answer. Concierge shows files as tiles: pictures as thumbnails, the rest as file rows ("Created · CSV · 32 bytes"), each opening in one click. Ensemblr shows a diff summary, files with +/−, each opening its diff. One entry kind with two presentations, file tiles and diff rows. |
| Checkpoint | Ensemblr | A notice line with Restore, where the Harness took a checkpoint. Only Ensemblr uses it for now. |
| Notice | Ensemblr | A centred line of `SMALL` secondary text between two hairlines: context compacted, a message queued, "You stopped the turn". |
| Failure | Ensemblr | The triangle, one sentence in `BODY` 500, a second line in secondary saying what happens next, and only the recoveries that failure earns, as small outline buttons. A rate limit counts down. It is announced as an alert. A stopped turn is a notice, not a failure. |
| Loading older | Ensemblr | Three flat bars at a line's height, with no shimmer. |

## A turn, live and settled

- **While it runs:** its entries stream in order, each tool call on its live
  line. The last line of the column is the working row: the mark, what is
  under way ("Running a command · 55s") and the elapsed time. It is the only
  thing that moves.
- **Once it ends:** the thinking, tool calls and sub-agents between the
  prompt and the answer fold into one line (Concierge's): "Worked for 9s ·
  4 tool calls", with a failure count in the triangle's colour when any
  failed. One click opens the ledger in place, and another folds it again.
  What still needs the user never folds. A failed call stays visible as its
  own line under the fold.
- **The final answer is set apart:** it follows the work line with nothing
  between. Under it sits a row of quiet actions: Copy (the answer as
  Markdown), and Copy as plain text in its menu. The row is visible on the
  latest turn and shows on hover on earlier turns. The turn's Changes follow
  the actions.
- **A turn that ends in a failure** keeps its ledger open, so the call that
  failed is in view.

## The view-model

`ensemblr_ui::timeline` holds plain data and depends on no crate of either
app. Each app maps its own events into it:

- `Entry`: one of
  - `Prompt { text, stored, attachments, pending, can_branch }`
  - `Answer { markdown, stopped }`
  - `Thinking { text, seconds, streaming }`
  - `Tool(ToolCall)`
  - `SubAgent(SubAgent)`
  - `Tasks(Vec<TaskItem>)`
  - `Approval(Approval)`
  - `Questions(QuestionsState)`
  - `Changes(Changes)`
  - `Checkpoint { label, can_restore }`
  - `Notice(text)`
  - `Failure(Failure)`
  - `Loading`
- `ToolCall { kind: ToolKind, verb, target, state: CallState, duration,
  input: CallInput, output_head, output_cut }`
  - `ToolKind`: `Read | Write | Edit | Search | Shell | Web | Mcp { server } |
    SubAgent | Other`
  - `CallState`: `Running | Done | Failed { reason } | AwaitingApproval |
    Stopped`
  - `CallInput`: `Command(text) | Diff(Vec<DiffLine>) | Url(text) |
    Json(text) | None`
- `Turn { entries, state: TurnState (Running | Done | Failed | Stopped),
  worked: Duration, calls, failed_calls }`: the components fold a settled
  turn from it.
- `Changes::Files(Vec<FileTile>) | Changes::Diff(Vec<FileDiff>)`.
- Actions go out as callbacks the app supplies (open, copy, branch, restore,
  recover, answer, allow). The components never call a client.

Words that differ per Harness come from the app ("Claude", "Codex", "Pi"), and
the components take them as text. The Markdown plugin is renamed from
`markdown::Claude` to `markdown::Answer`.

## Concierge vs Ensemblr

The two apps share the timeline's grammar. They use the same entry kinds,
states, spacing, the way a turn settles, the way a result opens, and the way
the final answer is treated. What differs is what they are for. Concierge
does everyday work for people who don't write code, and Ensemblr does coding
work for people who do. That difference is a `Preset` the app passes to the
components, never a fork of them. Each knob below is a field of the preset.

| Knob | Concierge | Ensemblr |
| --- | --- | --- |
| `tool_line` | `Plain`: one sentence in the past tense once it is done, the present while it runs. Examples: "Read march.pdf", "Searched Gmail for invoices", "Created totals.csv", "Running a command". | `Technical`: the verb in ink, then the target in mono. Examples: "Read src/main.rs:10–40", "Bash cargo test -p core", "Edit src/lib.rs". |
| `target` | `FolderName`: a path shortened to the Folder-relative name (the file name when that is unique in the turn). The full path is in the tooltip. | `Path`: the workspace-relative path with its line range when the call has one. |
| `input_shown` | `BehindDetails`: the raw command, arguments and JSON appear only when the line is opened, under a "Details" label. | `UpFront`: a shell call's command is the line's target. Opened, the line shows input and output at once. |
| `edit_counts` | `Off`: "Changed totals.csv". | `On`: "+12 −3" in tabular figures at the line's end, before the duration. |
| `rich_results` | `None`: every result opens as text. | `Diffs` and `Tests`: an edit opens as a −/+ diff. A test run's line says "612 passed · 2 failed", and the failed tests are listed when it opens. |
| `changes` | `Files`: the turn's Outputs as tiles under the answer, pictures as thumbnails and the rest as file rows. | `Diff`: a diff summary under the answer, with files, +/− and each file's diff one click away. |
| `durations` | `Hover`: a call's duration shows on hover and on the working row. The work line says the turn's total. | `Always`: every line ends in its duration, the ledger's right edge. |
| `sub_agents` | `Card`, the shared card with its steps folded. | `Card`, the same card, with its steps open while it runs. |

Both apps keep everything else the same:
- The column, the spacing and the type ramp.
- The prompt bubble.
- The answer renderer, with tables that grow into the gutters and code
  blocks with Copy. Concierge's answers lean on prose and tables, and
  Ensemblr's on code blocks and diffs. That difference comes from what the
  agent writes, not from the renderer.
- Thinking, the approval and question cards, resolved lines, notices,
  failures, the working row, a settled turn's work line, and the final
  answer's action row.

A knob changes words and density, never layout rules. A new difference
between the apps is added as a preset field with a row in this table.
