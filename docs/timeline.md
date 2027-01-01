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
  gutters on either side. The composer and the cards match it, and so do
  tables, which wrap or scroll inside it (ADR 0135). Both apps already use
  this column.
- Spacing comes from the shared scale (`ensemblr_ui::space`):
  - 24 above each prompt, so turns read as blocks (Ensemblr).
  - 12 between entries of different kinds (both apps).
  - 0 inside a run of one-line entries: tool calls, thinking, resolved
    approvals, answered Questions, a turn's work line. Their lines stack
    flush, and their durations form one right edge (Ensemblr's ledger).
  - An opened ledger's rows hang flush from its head too, but the agent's
    words among them keep their 12 above and below, so a sentence between
    calls reads as its own beat. The ledger's rail runs on through that
    room.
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
| Prompt | Concierge, T3 Code | The user's words verbatim, in a bubble on the sunken step, right-aligned, at most 80% of the column. Stored text sits as small cards above it, and attachments as chips under it (Ensemblr). Past 8 lines or 600 characters it is cut, at a line or a word, with Show more, which shows only when something is hidden (Ensemblr). Branch from here is a ghost icon at the bubble's top left when the Harness can branch. A prompt not yet recorded says "Sending…" under it, or leaves it to the working row (the preset's `sending`). Its links are live (`markdown::links`): `http://` and `https://` addresses, bare `www.` hosts and e-mail addresses, with or without `mailto:`. A trailing `.`, `,`, `;`, `:`, `!`, `?` or quote, and a `)` or `]` the link didn't open, stay outside it. They draw as an answer's links do, open in one click the same way, and wrap inside the bubble; a drag across one selects it and opens nothing, and a copy gives back the text as typed. |
| Answer | both | Markdown with no frame, in the shared renderer. Tables wrap before they scroll and grow into the gutters. Code blocks carry the language tag and a Copy button. Text a stop cut short ends with "Stopped before it finished." in secondary. In Ensemblr, inline code that names a file of the worktree, once the daemon confirms it, is the prompt's file chip: the file name and its line, the full path in its tip. A click opens it as a tool call's path does, and a right click opens the file's menu under the chip, with an All files row's items, in place of the text's; so does one on a prompt's file. |
| Thinking | Ensemblr | One line: "Thought for 12s". One click opens its text in secondary, indented to the label. While it streams: the working mark and its last sentence. |
| Tool call | Ensemblr | One 28 px line: the kind's icon, the verb in ink, the target in mono, the duration flush right. Running shows the working mark in the duration's place. In Ensemblr, a shell command that holds the turn has a Move to background button there instead, on a Harness that can move one; it is off from the press until the daemon answers, and never opens the line (ADR 0329). Failed shows the triangle and the duration. Done carries no mark. The chevron shows only on hover or while open. One click opens the input and the first 2 KB of output on the sunken step, indented to the verb. The input is the command for a shell call, a compact −/+ diff for an edit or a write, the URL or query for web, and pretty JSON for MCP and anything else. Awaiting approval shows the diamond in the needs colour and "Waiting for you". In Ensemblr the path of a Read, Write or Edit (and an image read) is a quiet link. It is unchanged at rest, takes an underline in its own colour while the pointer is on its line, and turns link ink with a link-coloured underline when the pointer is on the path itself; it dims while pressed and is a keyboard stop of its own. Its tip says "Open in a tab", with the full path in mono under it when the line shows the path shortened. A click opens the file in a tab: its diff when a finished edit or write left a change the worktree still has, else the file as it is now. The rest of the line still opens and folds the call. A ranged Read opens its file at its first line. A right click on the line offers Open in Tab, Open Diff in Tab while the worktree has a change to the file, Copy Path and Show in Folder. Concierge leaves the path as text. |
| Image read | both | A read whose file is called as a picture is (png, jpg, gif, webp, heic, bmp, tiff, svg), or whose result returned an image, on any Harness. Its line is a tool call's with the picture's icon, worded as the preset words a read. Opened, it shows the picture first, indented to the verb: as wide as the column allows and at most 320 tall, its shape kept, rounded on the surface step, its name and size in pixels muted under it. One click on the picture opens the file the agent read in a preview tab in Ensemblr, and in the system's viewer in Concierge. In Ensemblr the picture takes a thin ring in the link colour under the pointer and dims while pressed, as the path does; its tip says "Open in a tab" under the same rule as the path's. A right click on it offers Open in Tab, Open in Image Viewer, Show in Folder and Copy Path. The call's raw input and output wait under a small Details disclosure, folded until opened. A picture that can't show is a quiet placeholder with the file's name and why. |
| Sub-agent | Ensemblr | A card on the surface step: its mark, what it was asked, its kind, "14 steps · 2m 11s", and a chevron. Cards that sit back to back share one frame, split by hairlines: the first rounds only its top corners, the last only its bottom ones, those between none, and each card's hover stays in its own band. Its steps are folded until it is opened; in Ensemblr they are open while it runs. Opened, it shows its steps as ledger lines and then its end, all inside the card's frame, which goes on to the next card (ADR 0328). The end is its result as Markdown, or for one that failed the failure row: the sentence, what to do, the raw error under Details, and only the ways on that work from there. A finished one's mark is the check in ink, not green. |
| Task list | Ensemblr | One line: "Tasks · 3 of 7 done". It stays open while its turn runs, and folds to the line when the turn ends. |
| Approval card | both | The attention card (`rounded_xl`, border, surface, `shadow_sm`, an accent edge): the call in words ("Claude wants to run a command"), why it asks, the call's input in mono on the sunken step, then Details on the left and Deny, the lasting allow and the one-time allow on the right. |
| Question card | Concierge | The card with its steps, options, Something else…, a note, a preview, then Decline, Back and the button that goes on. The row the keyboard is on takes the ink fill and edge. |
| Approval or Question, resolved | Ensemblr | One line: the shield or the question mark, the outcome word in ink ("Allowed", "Denied", "Withdrawn"), and the tool and target, or the answer straight after the Question. |
| Changes | both | What a turn made or changed, under its answer. Concierge shows files as tiles: pictures as thumbnails, the rest as file rows ("Created · CSV · 32 bytes"), each opening in one click. Ensemblr shows a diff summary: a head with the tally, the +/− and Restore, then one row of chips with each file's name, the biggest change first, and "9 more" for the rest. Shown whole, each file gets a row with its folder and +/−. Every chip and row opens its diff. One entry kind with two presentations, file tiles and diff rows. Tiles past the grid's first row fold away until the user shows them all (see "A turn's files" below). |
| Notice | Ensemblr | A centred line of `SMALL` secondary text between two hairlines: context compacted, a message queued, "You stopped the turn". |
| Failure | Ensemblr | The triangle, one sentence in `BODY` 500 that names the Harness and is the same in both apps (`failures::sentence`), a second line in secondary saying what happens next, the Harness's own words under a Details toggle that starts closed, and only the recoveries that failure earns, as small buttons. The first one on the newest failure is the primary button. A rate limit counts down. It is announced as an alert. A stopped turn is a notice, not a failure. |
| Loading older | Ensemblr | Three flat bars at a line's height, with no shimmer. |

## A turn, live and settled

- **While it runs:** its entries stream in order, each tool call on its live
  line. The last line of the column is the working row: the mark, what is
  under way and for how long ("Running a command · 55s"). It is the only
  thing that moves.
  - While the row names a call, the time is that call's, counted from when
    it was made, as the duration on its line does once it returns.
  - With several calls running, Ensemblr names the newest. Concierge's
    "Running 3 tools" counts from the first of them to start.
  - With no call running, and while the agent writes, thinks or waits for
    the user, the time is the turn's.
- **Once it ends:** everything up to its last tool call folds into one
  line (Concierge's): "Worked for 9s · 4 tool calls", with a failure count
  in the triangle's colour when any failed. One click opens the ledger in
  place, and another folds it again. Four things stay in view:
  - The answer, what the agent said last, even when a tool call came after
    it.
  - Any longer message the agent wrote on the way: more than one line, or
    past 280 characters. An answer it made calls after, a report or a plan
    keeps its place; only the short notes between calls fold (ADR 0201).
  - Sub-agent cards and answered Questions, which record work and
    decisions. They sit under the work line, before the answer.
  - What still needs the user, which never folds.
  A failed call stays visible on the work line: its count is in the
  triangle's colour, and when the last call failed with nothing said after
  it, the work line says why. A call that failed on the way, which the agent
  got past, folds with the rest.
- **The final answer is set apart:** it follows the work line with nothing
  between. Under it sits a row of quiet actions: Copy (the answer as
  Markdown), and Copy as plain text in its menu. The row is visible on the
  latest turn and shows on hover on earlier turns. The turn's Changes follow
  the actions.
- **A turn that ends in a failure** folds like any other. Its failure row
  stays in view under the work line, which leaves the reason to it, so the
  failure shows without opening anything and is said once.

## A turn's files

A turn that made many files would otherwise stretch the timeline by a tile
row for every three of them. So the grid of tiles under its answer folds to
its first row (`draw::grid`).

- **Order.** The grid is three runs, each wrapping into rows: the pictures,
  then the other files, then the files found missing (deleted or moved since
  the turn made them). In each run the files the turn changed come before
  those it created, documents (PDF, Word, text, Markdown, HTML, slides,
  spreadsheets and CSV) before other files, and the newest first. Folded or
  whole, the grid keeps this order, so showing all only adds rows under the
  first.
- **The first row** holds as many tiles as fit side by side in the column,
  measured as it draws: three pictures in a 720 px column, two in one
  narrower than 712, at least one. Its tiles are the first of the pictures
  and the other files, in that order. A missing file never takes a place in
  it while any other file is there.
- **Folded.** A grid with more files than its first row starts folded, every
  turn. Under the first row, 24 px of the next row's tiles show, fading into
  the history: as many as the first row has, in its columns and at its
  widths, so the sliver never holds a column the row above doesn't, then a line in the timeline's quiet ink: a chevron and "Show
  all 106 files". A grid whose files fit its first row shows them all, with
  no control.
- **Whole.** Shown whole, the grid ends in "Show fewer". The tally above it
  ("104 files created, 2 changed") folds and unfolds it too, its chevron
  saying which way.
- **Keys.** Both controls are tab stops with the focus ring, take Enter and
  Space, and carry a tooltip.
- **Remembered.** The app keeps which turns show whole for as long as the
  history is open, so scrolling away and back, or a resize, never folds one
  again. Concierge keeps it with the other things the user opened in its
  history.
- **Folding from the end** pulls "Show fewer" up with the rows it hides.
  When the grid's top has scrolled out of view, Concierge scrolls the
  history back to it, so the tally, the first row and "Show all" sit at the
  top of the view and the reader stays on the grid. The history's scroller
  (gpui-component's `MessageScroller`) scrolls only to a row's top, so the
  control can't be kept at the very pixel it was at. Folding from the
  tally moves nothing above it, and at the end of the history the list's
  tail stays put, so the control there stays where it was.
- **Ensemblr** draws its own "N files changed" list until climb 4, not
  through this grid, so it doesn't fold yet. When it moves onto the shared
  timeline, its diff list gets the same fold with a threshold of its own:
  past about five rows.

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
- `Changes::Files { tally, tiles, all } | Changes::Diff(Vec<FileDiff>)`. A
  `FileTile` says whether the turn created or changed its file (`change`) and
  whether the file is missing; `all` is whether the user showed every tile.
- Actions go out as callbacks the app supplies (open, copy, branch, restore,
  recover, answer, allow). The components never call a client.

### What the code settled

The module (`crates/ensemblr-ui/src/timeline`) follows the sketch above.
Drawing Concierge's history through it settled these points:

- The column draws `Line { id, step, entry }`. `id.key` keys the line's
  elements and its debug selectors (`work-{key}`, `tool-{key}`,
  `user-message-{key}`, `copy-answer-{key}`, `notice-remedy-{key}`,
  `not-sent-{key}`, `subagent-{key}`, `permission-line-{key}`), and is
  unique among lines of its kind. `id.source` is the app's own index,
  handed back with every callback. `step` sets a line in under its head on
  a guide line, for an opened ledger. A line's hover reaches 8 px past its
  words on either side; a step keeps that reach inside itself, so a nested
  line's hover ends at its head's right edge, never past the card or the
  work line it opened from.
- Six entries join the sketch's. `Printed` is what a local command
  printed, under its name. `BackgroundEnd` is how a background task ended
  (ADR 0329): a line in a tool call's frame that opens to the command, the
  report and the end of the output. Only Ensemblr uses it. `SubAgentResult` is an opened card's end: its
  report, its `Failure`, or why there is nothing. A card's lines are built
  with `as_card_step`, and `Line.in_card` says where each sits in the frame.
  `Work` is a settled turn's line and `Working` the working row, which also
  draws the quieter "at work on another Machine" row. `Slot` is a place the
  app fills itself; Concierge's Question card, which owns the keyboard,
  sits there.
- The app words each call. `ToolCall.verb` is already in the tense of the
  call's state, and `target_full` is the tooltip over the line. `counts`
  (+/−), `rich` (a diff or a test run) and `file` (for the app's file menu)
  are optional. `CallState::Refused` is a call that never ran: quiet, and
  no failure of the agent's.
- `Changes::Files { tally, tiles, all }` carries a picture's thumbnail once the
  app has read it, and a file card's icon and, for a text file, its first
  lines, folded or open; an open Markdown file shows formatted or as its
  source. `Changes::Diff` lists files with their +/−.
- A failure's recoveries and a refused prompt's ways out are the same
  `Recovery` buttons, handed to the app's `recover` callback.
- `ensemblr_ui::failures` has what both apps say of a failure: the sentence,
  the shared buttons' words, Details, the status pages and a failed agent's
  row (`of_agent`). The line on what to do next, and the recoveries, are each
  app's own table (`model::chat::failure` in Ensemblr, `model::failure` in
  Concierge).
- Copy as plain text is a small menu button beside Copy under the final
  answer. Both show on the newest answer and on hover on earlier ones, and
  their line is there either way, so the row keeps its height.
- An approval card with no input has no Details.
- Both apps fold a settled turn by one rule, `timeline::fold`, which
  works on `Part`s: `Said { long }` (built by `Part::said`, which decides
  whether the words run long), `Call { failed }`, `Kept` (a sub-agent card,
  answered Questions, what waits for the user, a failure) and `Other`. It
  returns what folds, what stays in view and in which order, the answer,
  the call counts, and the last call when it failed with nothing said
  after. `settle` applies it to an app's `Line`s, as Ensemblr will in
  climb 4. Concierge applies it to its daemon's items in `model::rows`,
  which keeps only what is Concierge's own: where a Subagent card's steps
  go, and each turn's Outputs at its end. The rule's
  tests are in `ensemblr-ui`, and Concierge's tests still pin its rows.

### Ensemblr on the timeline

Ensemblr's list keeps one row per entry, so it still splices only what
changed. `model::chat::timeline::lines` gives each row the lines it draws,
and a row a settled turn folded draws none. The lines are laid out again
only when the rows, a toggle or the Session's detail change; streamed text
changes only the live row. A turn folds by `Part::of` and `fold`, the same
rule as Concierge's. A line that has to move to keep the fold's order goes
down to a later row, never up.

- A call waiting for approval carries the diamond on its own line, and its
  request draws nothing. A denied call is `Refused`.
- A settled turn that edited files ends with its diff summary after the
  answer. Restore sits on the summary's head when the turn started from a
  Checkpoint, and opens the restore dialog. Up to four chips show, as many
  as fit the column; two files with the same name each get the shortest run
  of folders that tells them apart. The summary stays shown whole once the
  user opens it, for as long as the Session's timeline is open, and gets a
  Show fewer line under it whenever the folded row hides files.
- A test run's line reads its counts from what cargo, nextest, pytest, jest
  or vitest printed. When it failed, the work line says how many tests did.
- Codex, Pi and Muse Code name their tools as Claude Code does. An edit's diff comes
  from Claude's `old_string` and `new_string`, from Pi's `MultiEdit`
  `edits`, or from Codex's unified `diff`, so all three read the same.
- Two fields joined the shared model: `Prompt::note`, the small line under
  a Steer ("Sent while the agent worked"), and `Recovery::menu`, the choices
  a recovery opens, such as the Permission mode menu of a tool refused in
  Read only.

Words that differ per Harness come from the app ("Claude", "Codex", "Pi"), and
the components take them as text. The Markdown plugin is renamed from
`markdown::Claude` to `markdown::Answer`.

## The rail of prompts

A thin column of ticks against the history's left edge, one per prompt the
user wrote, for getting back to an earlier turn without scrolling through its
work. It is `ensemblr_ui::timeline::rail`, and it is the same in both apps.
It shows whenever it has room, not only on hover.

- **Ticks.** Each tick is a 2 px line on a 12 px row (`space::STACK`), so
  ticks sit 12 px apart. The rows touch, so each tick's hit target fills the
  room between it and its neighbours, and hovering anywhere on the rail lands
  on a tick. The rail is 24 px wide and sits 4 px in from the history's left
  edge (`space::TIGHT`) at every width. It stays at least 8 px clear of the
  reading column that tables keep to (ADR 0135) and never shifts the column.
  - The tick of the prompt the reader is at is 16 px long, in the accent.
    That prompt is the last one that starts at or above the viewport's top,
    with 24 px of slack for the room above a prompt.
  - The others are 9 px long, in the secondary ink at half strength. Under
    increased contrast they take the secondary ink whole, which holds 7:1.
    While the pointer is on the rail, or a jump from the keyboard shows its
    card, they also take the secondary ink whole.
  - The ticks around the current one are magnified a little, falling off
    with distance: right beside it, 12 px long and 30% of the way from the
    resting ink to the strong ink; two away, 10.5 px and 15%. The rest stay
    at rest. The same rule holds in light, dark and increased contrast,
    since it starts from whichever resting ink applies.
  - The tick under the pointer grows to 12 px and brightens.
  - The rail has no primary action, selection or focus ring, so it takes no
    accent in either app (ADR 0129).
- **Spacing.** Ticks are spaced evenly in prompt order and centred on the
  rail's height. Spacing them by scroll position would bunch the ticks of
  short turns together. When more prompts exist than rows fit, the rail shows
  the run that fits around the current prompt: 51 in a 640 px rail. The five
  ticks before a cut end fade out, about 60 px of rail, so the reader can
  tell the conversation goes on.
- **Card.** Hovering a tick shows a card beside it on the popover surface
  with its edge and shadow, 320 px wide. The prompt's first line sits on top,
  in `BODY` at medium weight and cut to one line. Under it, in `BODY`
  secondary, comes the start of the reply as plain text, cut to three lines.
  The card floats over the history and is kept 8 px inside the window.
- **Jumps.** Clicking a tick scrolls its prompt to the top of the history.
  The scroll is instant, since GPUI's message scroller has no animated
  scroll. Previous Prompt and Next Prompt do the same from the keyboard and
  show the card of the prompt they land on for 1.6 s. Previous first goes
  back to the top of the turn the reader is in, then to the prompt before.
- **Where it sits.** The ticks centre on the history's height, level with
  the middle of what the reader is reading and away from the tab strip above
  and the composer and Jump to latest below.
- **When it hides.** The rail draws nothing with fewer than two prompts, or
  when the reading column's left edge sits less than 36 px from the history's
  edge (`rail::CLEARANCE`: the 4 px inset, the rail's 24 px and 8 px of clear
  room). With the column at its widest, 720 px, that is a history narrower
  than 792 px.
- **Keys.** Concierge's Alt+Up and Alt+Down already belong to Previous Task
  and Next Task, and ⌘⇧↑ selects text in a field on a Mac. The prompt
  commands are Ctrl+Shift+Up and Ctrl+Shift+Down on Linux, ⌃⌘↑ and ⌃⌘↓ on
  macOS. Both can be changed in Settings and appear in the View menu.
- **Where it is.** Concierge's Task history has it. The Quick panel does not:
  it holds one question and its answer, and it has no gutter beside its
  column.

### Adding it to a history

The rail reads where the reader is from the screen, because a virtual list
keeps its scroll position to itself. An app wires it in four steps:

1. Make one per history. `on_jump(row, window, cx)` scrolls the app's list so
   `row` is at its top:
   `cx.new(|_| Rail::new(move |row, _, cx| rows.update(cx, |rows, cx| { rows.scroll_to_item(row, cx); })))`.
2. Each time the rows are laid out, hand it the prompts:
   `rail.update(cx, |rail, cx| rail.set_prompts(prompts, cx))`, each prompt
   being `RailPrompt::new(row, prompt_text, reply_markdown)`.
3. Let it measure. In the scrolling area, a `relative` parent, put
   `rail.read(cx).probe().viewport()` before the list. Wrap each row the list
   draws in `probe.row(index, row)`, and put the rail entity after the list.
4. Bind `rail::PreviousPrompt` and `rail::NextPrompt`, and route them to
   `rail.update(cx, |rail, cx| rail.jump(Step::Previous, window, cx))`.

## Concierge vs Ensemblr

The two apps share the timeline's grammar. They use the same entry kinds,
states, spacing, the way a turn settles, the way a result opens, and the way
the final answer is treated. What differs is what they are for. Concierge
does everyday work for people who don't write code, and Ensemblr does coding
work for people who do. That difference is a `Preset` the app passes to the
components, never a fork of them. Each knob below is a field of the preset.

| Knob | Concierge | Ensemblr |
| --- | --- | --- |
| `tool_line` | `Plain`: one sentence in the past tense once it is done, the present while it runs. Examples: "Read march.pdf", "Searched Gmail for invoices", "Created totals.csv". A shell call says what it ran, from `timeline::shell_words`: the Harness's description when it gave one ("Checked the working tree"), else the program, a subcommand or two and a file's name from the last command of a chain, without settings or `sudo` ("Ran git status", "Ran python3 summarize.py"), cut at 60 characters. Secrets show as •••, in the tooltip and Details too, which hold the command in full. "Ran a command" is left for a command with nothing usable in it. | `Technical`: the verb in ink, then the target in mono. Examples: "Read src/main.rs:10–40", "Bash cargo test -p core", "Edit src/lib.rs". |
| `target` | `FolderName`: a path shortened to the Folder-relative name (the file name when that is unique in the turn). The full path is in the tooltip. | `Path`: the workspace-relative path with its line range when the call has one. |
| `input_shown` | `BehindDetails`: the raw command, arguments and JSON appear only when the line is opened, under a "Details" label. | `UpFront`: a shell call's command is the line's target. Opened, the line shows input and output at once. |
| `edit_counts` | `Off`: "Changed totals.csv". | `On`: "+12 −3" in tabular figures at the line's end, before the duration. |
| `rich_results` | `None`: every result opens as text. | `Diffs` and `Tests`: an edit opens as a −/+ diff. A test run's line says "612 passed · 2 failed", and the failed tests are listed when it opens. |
| `changes` | `Files`: the turn's Outputs as tiles under the answer, pictures as thumbnails and the rest as file rows. | `Diff`: a diff summary under the answer, with files as chips until shown whole, +/−, Restore, and each file's diff one click away. |
| `durations` | `Hover`: a call's duration shows on hover and on the working row. The work line says the turn's total. | `Always`: every line ends in its duration, the ledger's right edge. |
| `sending` | `WorkingRow`: the working row says "Sending", and the prompt keeps the height its recorded copy will have, so nothing moves when the copy takes its place (ADR 0052). | `Under`: "Sending…" under the prompt. |
| `images` | On: an answer's pictures show inline, resolved by the daemon. | On, the same way: a file only inside the Workspace's worktree. |
| `video` | On: a video shows as its poster or a tile with a play button. | On, the same way. |
| `link_cards` | On: a link alone on its line to a known host shows as a card. | Off: it stays a link. |
| `charts` | On: a fenced `chart` block shows as its chart. | On, the same way. |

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

## Rich answers (ADR 0132)

A final answer shows what it is about, not only text about it. The shared
Markdown renderer in `ensemblr-ui` draws images, video, link cards and charts
inline, so both apps get them. Each app's preset sets which are on by
default.

| Piece | Shown | Concierge | Ensemblr |
| --- | --- | --- | --- |
| Image | Markdown image syntax and image Outputs, as a preview at the column's width or narrower, at most 360 tall, `rounded_lg`, its alt text as the caption. One click opens it in the system viewer. | On | On |
| Video | A poster frame when the daemon has one; otherwise a neutral tile with the file name and the duration when known. A play button opens the file in the system player. There is no inline player, because GPUI has none. | On | On |
| Link card | A link alone on its line to a known video or page host shows as a card: the title, a thumbnail, the host. One click opens it in the browser. | On | Off |
| Chart | A fenced `chart` block, drawn natively. | On | On |

### What the code settled

The renderer is `ensemblr_ui::markdown::Answers`, which the timeline's
column picks from its preset (`Preset::shown`). `markdown::Answer` draws
the defaults, pictures, video and charts without link cards, with every
picture a placeholder. Ensemblr's transcript draws with
`SessionTimeline::answers`, `Preset::ensemblr()`'s pieces with its
pictures through the daemon.

- **The resolver.** An app supplies a `markdown::Resolver`, through the
  timeline's `Actions::media` or `Answers::media`. Its `resolve(reference,
  link)` and `load_once(url)` answer a `Media` later, on the UI's thread:
  `File { path, poster, duration }`, `Blocked { name, reason, load }`,
  `Pending`, `LinkCard { title, thumbnail, host, url }` or `Link`. Its
  `open` opens a picture in the system viewer, a video in the system player
  and a page in the browser. `NoMedia` is the resolver of an app that has
  none. Concierge's asks its daemon for the Task (`state::pictures`), and
  Ensemblr's for the Session (`state::chat::pictures`, protocol 11's
  `Request::Media`).
- **The daemons share how.** `ensemblr-media` reads a local file inside a
  chat's reach, links and `..` resolved, and fetches a web address with no
  cookies or referrer, one redirect at a time, each hop public, at most
  10 MB of an image type, into a private cache. Each daemon decides when:
  Concierge's under *Load images from the web* and Full access, Ensemblr's
  under `app.appearance.loadImagesFromWeb` (on by default), a file only in
  the Workspace's worktree. *Load image* fetches once, over `http` too,
  still from public addresses only.
- **Code blocks are coloured in both apps** (`ensemblr_ui::highlight`):
  tree-sitter runs on a worker, never in a frame, and every colour is
  lifted to 4.5:1 on the code block's `muted` surface.
- **The cache.** Each answer is kept per resolver's `scope` and reference,
  asked once, drawn as pending until it comes, and asked again 500 ms after
  a `Pending`. The view that showed it redraws when it comes.
- **Nothing else loads a picture.** The renderer reads only files the
  resolver handed back. A picture inside a line of text shows as its alt
  text, and raw HTML that would load one shows as its text.
- **A video on the web** is asked about as a link, so it is never fetched
  as a picture: a known host gives a card, anything else a tile whose play
  button opens the address.
- **The chart's colours** are the theme's `chart.1` to `chart.5`, the same
  in both looks. A test holds each at 3:1 on every surface in light and
  dark, and every pair apart under protanopia, deuteranopia and
  tritanopia.
- **A chart's data** shows through the shared table renderer, its values
  aligned right.

### Where pictures come from

The UI never fetches anything itself. Every image, poster and thumbnail
comes to it as a file the daemon resolved (ADR 0002, 0003). The rules are the
daemon's.

- **A local file** shows only when it is inside one of the Task's Folders or
  among its Outputs. Any other path shows a placeholder that names the file
  and says it is outside the Task's Folders.
- **A remote URL** is fetched by the daemon:
  - Only under the setting *Load images from the web*. It is on by default,
    for `https` only.
  - With no cookies and no referrer, at most 10 MB, and only image content
    types.
  - Into the Task's cache, so a picture is fetched once.
- **A remote URL the daemon doesn't fetch** shows a placeholder: an
  `http` one, any URL while the setting is off, or one that failed. The
  placeholder carries the host and a *Load image* action, which asks the
  daemon to fetch that one image once.
- **A link card's title and thumbnail** come the same way, from the page's
  oEmbed or Open Graph data, for YouTube, Vimeo, GitHub and Wikipedia. A link
  to anywhere else stays a link.
- **The daemon reaches only public addresses.** A name that resolves to this
  computer or its local network reaches nothing, and neither does a
  redirect through one. The check happens where the fetch connects. A proxy
  the environment names is the user's own, so what it reaches is up to it.
- **Each fetch carries no cookie and no referrer.** It follows at most 5
  redirects, and it goes through the system proxy.

### The picture an image read shows

An image read's picture comes the same way, through the resolver's
`resolve_read`, with the call's id and the path it read. The daemon answers
in this order:

1. **The image the call's result returned.** Claude Code's `Read` of a
   picture returns the picture as an `image` block. The daemon keeps it in
   the Task's cache, under the call, so the picture shows what Claude saw
   even once the file is gone. At most 10 MB is kept.
2. **The file the call read**, under a local picture's rules above: inside
   the Task's Folders, its Project's, its Scratch (where its `.work`
   directory is) or its Outputs, and at most 10 MB.
3. **Otherwise a placeholder** that names the file and says why: it is
   gone, outside the Task's Folders, or too large.

The UI reads the file it was handed off the main thread, at most 32 MB and
16,384 px a side, and makes it down to 1,440 × 640 to draw. Past those caps
it shows the placeholder, so a huge picture never stalls the window. Each
driver hands its read as Claude Code's `Read`: Pi's `read`, and Codex's
`imageView`, whose result says "[an image, image/png]" as a result's text
says it for any image it returned. Ensemblr picks image reads up when its
transcript moves onto the shared timeline (climb 2). Its daemon then needs a
resolver of its own, limited to the Workspace's worktree and its own
scratch; until it has one, every image read shows the placeholder.

### Charts

A fenced block whose language is `chart` holds a small JSON spec, a subset of
Vega-Lite:

```chart
{ "mark": "bar",
  "title": "Spend by month",
  "data": { "values": [ { "month": "Jan", "spend": 1240 }, { "month": "Feb", "spend": 980 } ] },
  "encoding": {
    "x": { "field": "month", "type": "ordinal", "title": "Month" },
    "y": { "field": "spend", "type": "quantitative", "title": "Spend", "unit": "€" },
    "color": { "field": "vendor" } } }
```

- **What a spec may hold:**
  - `mark`: `bar`, `line`, `area` or `point`.
  - Inline `data.values`.
  - `encoding` with `x` and `y`, each a `field`, a `type` and an optional
    `title` (`y` also takes an optional `unit`), and an optional `color`
    field for series.
  - An optional `title`.
  Anything else is ignored. A spec is at most 1,000 points.
- **How it is drawn:**
  - In the theme's chart colours, a colour-blind-safe series palette that is
    legible in light and dark.
  - The axes take labels and ticks from the shared type ramp.
  - The chart is the column's width at most and 240 tall.
  - With more than one series, a legend sits under the chart, and a line
    chart also gets a different mark per series.
- **Its actions:** *View data* swaps the chart for its data as a table,
  drawn by the shared table renderer, and back. *Copy* puts the data on the
  clipboard as tab-separated text.
- **A spec that doesn't parse** shows as the code block it is, with a muted
  line under it: "Couldn't draw this chart." It never panics.
- **How the agent learns the format:** each app's daemon adds one line to
  the extra system prompt it already gives a Task (ADR 0001; nothing narrows
  where settings come from). The line says a fenced `chart` block with this
  spec draws a chart.

The parser and the chart's layout arithmetic live in a crate with no GPUI,
so Concierge's Published copy draws the same chart as an SVG. A Published
copy also shows images:
- a local image, from the bytes published with the copy;
- a remote one as a link, never fetched for the reader.
