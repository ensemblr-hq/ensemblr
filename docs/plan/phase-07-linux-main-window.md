# Phase 7: Linux UI: tray and Main window

- Linear: [THE-241](https://linear.app/theswisscheese/issue/THE-241)
- Milestone: M2 Linux app
- Depends on: [phase 4](phase-04-daemon-protocol-client.md). Can run
  alongside phases 5 and 6.
- ADRs: 0002, 0003, 0005, 0015
- Crate: `concierge-linux`

## Goal

A resident GPUI app that starts at login with its windows hidden, owns the
tray icon and shows the Main window. Everything it shows comes from the daemon
through `concierge-client`.

## Work

- Pin `gpui` and `gpui-component` to one Zed commit. They come from GPUI
  Kit's `gpui-pre` snapshots on crates.io, not Zed git (ADR 0015), so
  `allow-git` stays empty. `concierge-linux` keeps a stub `main` on macOS so
  the workspace builds there.
- The Main window draws its own title bar and follows the desktop's light or
  dark appearance.
- A tray icon over StatusNotifierItem, for example with the `ksni` crate.
  GNOME needs the AppIndicator extension, so say that in the UI when the tray
  can't register.
- The Main window: a Task sidebar with Projects, standalone Tasks and
  Automations; a Task view with streaming text, tool calls and Outputs;
  permission request cards for Ask mode; pickers for Access level, Approval
  mode and Grants (Grants stay disabled until
  [phase 10](phase-10-linux-grants.md)); search over the store.
- New Chat, new Cowork task, new Project, and attaching a Folder through the
  XDG file chooser portal (`ashpd`). Instructions open in the user's editor.
- Clear states for an unreachable daemon, a version mismatch and a `claude`
  that isn't logged in. A `claude` that is missing or signed out gets the
  setup screen instead of the sidebar (ADR 0050, THE-268): it shows whether
  Claude Code is installed and signed in, links to the setup guide, starts
  `claude auth login` for a Claude subscription or the Anthropic Console,
  and moves on by itself once both pass. The Quick panel points to it.
- No behaviour in the UI. If the macOS app would need the same logic, it
  belongs in the daemon.
- View-model tests with GPUI's test context.

## Waiting on other phases

Phase 7 started before phases 5 and 6. Phase 5 landed while it was being
built, so Projects, New Project, New Cowork task, Folders (chosen through the
file chooser portal) and Instructions are wired to its requests. What the
daemon can't do yet stays visible but disabled:

- Changing the Access level needs the sandbox from
  [phase 6](phase-06-linux-sandbox.md). Until then the picker shows Full
  access, the only level the daemon runs.
- Automations in the sidebar come with [phase 9](phase-09-automations.md).
- The daemon has no Project list subscription, so a Project created
  elsewhere, by the CLI say, shows up in the Main window only once one of
  its Tasks changes or the UI reconnects.

The daemon gained two requests for this phase: `Search` over the store, and
`CheckClaude`, which says whether `claude` is installed and logged in.

## The Composer

The first Composer was a bare text box. It grew, after the phase closed, into
what a Task needs to be driven without the terminal:

- A Model picker per Task. A new Task starts on Claude Code's default; the
  list of Models, and of slash commands, comes from `claude`'s own handshake
  (ADR 0026).
- Attachments, chosen through the file chooser portal, dropped on the
  Composer or pasted into it: Ctrl+V attaches the files a file manager
  copied and a copied picture (ADR 0035). The daemon copies each into the
  Task's Scratch, outside its Outputs (ADR 0026).
- What another app shares lands in a Task's Composer, unsent: files as
  Attachments, text and links in the field (ADR 0039).
- "/" completes the slash commands `claude` offers; Claude Code runs them.
  Those that only work in Claude Code's terminal are dimmed and tagged, and
  what a command Claude Code runs by itself prints shows as its Command
  output, not as Claude's message (ADR 0046).
- "@" Mentions a file the Task can reach at its Access level: its Folders,
  its Project's directory, its Scratch and its Outputs, and the home
  directory at Home access and Full access, searched by the daemon within
  `Reach` (ADR 0026).
- Dictation with whisper.cpp in the Linux UI, on the device, with the speech
  model downloaded on first use (ADR 0027).
- The Model picker lists Claude Code's pick and the newest model of each
  family, not every older version (ADR 0029).

## Filing Tasks

The sidebar also grew, after the phase closed, the ways to keep a long list
of Tasks in order (ADR 0028):

- Claude Code titles each Task after its first message. The first line
  stands in until its title arrives, and stays when none does.
- Right-clicking a Task opens Rename, Pin or Unpin, and Move to Project.
  Rename edits the title in place.
- Pinned Tasks have a section above the Projects, in the order the user
  gives them.
- Dragging a Task onto a pinned Task pins it in that place, onto a Project
  moves it in, and onto the Tasks section takes it out of its Project. A
  Task that leaves the pinned ones by a drag is unpinned. A moved Task
  resumes its conversation in its new place.

Then came deleting, and an order the user gives every list (ADR 0030):

- Right-clicking a Task also opens Delete. After a confirmation, the Task
  leaves the list and search, and its Scratch goes with it. When the Task
  is a Run, the confirmation says Run history keeps the Run without its
  conversation. Opening a Task the daemon doesn't have, from a Run, search
  or `concierge attach`, says "This Task was deleted" with a way back
  (ADR 0047).
- Right-clicking a Project, or its ⋯ button, opens Rename, Instructions,
  Attach Folder and Delete. Rename edits the name in place. Deleting a
  Project, after a confirmation, moves its Tasks out of it and removes its
  Instructions; a Project an Automation runs in can't be deleted.
- Dragging a Task onto an unpinned Task puts it in that place, in that
  Task's list. Writing in a Task brings it back to the top; Claude's own
  work doesn't move it.
- Dragging a Project onto another orders the Projects. Projects never
  placed follow the placed ones by name.
- Clicking a Project folds its Tasks away or brings them back, and the
  window remembers which are folded. A folded Project still shows the open
  Task.

## Following a turn

The Task view's history then grew ways to follow a long turn (ADR 0031):

- While Claude works, the history ends with a row that says what it is
  doing and how long the turn has run.
- The user's message shows at the end of the history the moment it is
  sent, with that row under it, and the daemon's copy takes its place
  without moving anything. A message the daemon refuses stays there with
  the reason, Retry and Edit, and goes back into the Task's draft when the
  Task closes (ADR 0052, THE-271).
- Once a turn is over, the tool calls and notes before its answer fold
  behind one row that says how long Claude worked, how many tools it called
  and how many failed. A click opens them again.
- Each turn's Outputs come together at its end: pictures as tiles, text
  files with their first lines, other files with their type and size. A
  picture the user sent shows as a thumbnail.
- The text of every message can be selected, the user's own as they typed
  it. Right-clicking a message opens Copy, greyed out with nothing
  selected, and Select All, which selects that message. Ctrl+C and Ctrl+A
  do the same from the keyboard; Cmd waits for the Mac's history (phase 12).
- Under Claude's answer to a finished turn, a button copies the answer as
  Markdown, without its tool calls, and shows a check for a moment. It
  always shows under the newest answer, and under earlier ones on hover.
- Each Subagent Claude starts is a card that stays in view outside the
  folded work (ADR 0053, THE-272). It shows the Subagent's description and
  type, whether it runs, finished, failed or was stopped, how long it took
  and how many tools it called. Subagents started together stack as one
  group. Opening a card shows the Subagent's text and tool calls as they
  happen, then its answer. The Task stays at work while any Subagent runs,
  after Claude's turn too, and the header says how many run; Stop stops
  them.

A new Task now starts with the Access level and Approval mode the user last
switched a Task to, kept by the daemon across restarts (ADR 0032). New Chat,
New Cowork task, a Project's new Task and the Quick panel all use them.

Settings has a Storage section (ADR 0051, THE-267): the space Scratch,
attachments, Outputs outside Scratch, Claude Code session files, the speech
model and the database take; every Task, deleted ones included, with its
files; the orphans; and ways to move any of it to the trash. Deleting a Task
lists the files it made outside its Scratch with checkboxes, unticked. A
deleted Task with nothing left on disk leaves the list, and a line under it
says how many are hidden (ADR 0085, THE-296).

Changed on 2026-10-23 (ADR 0101): the Storage section is called "Tasks and
storage", and its list of Tasks comes right under the totals. Each Task has
a checkbox, and the picked Tasks are deleted together after one question
that lists them: a live Task as the sidebar deletes it, a deleted one by
moving its Scratch and session files to the trash.

Work files stay out of the way (ADR 0057, THE-279): the files a Task makes
in hidden folders, such as its Scratch's `.work`, or in `node_modules`. The
turn cards leave them out, and the Outputs panel lists them under the
Outputs in a folded "Work files (N)" section. A file that is gone leaves
the panel and its counts, and its chip in a turn's card turns grey and
stops opening. Storage lists each Task's work folder on its own.

Settings has a Connectors section (ADR 0056, THE-274): every MCP server
Claude Code loads, with its kind (Online service, App on this computer or
Program on this computer), its status and the reason when it didn't start,
its tools, and an Allowed / Ask first / Off switch for all Tasks. A Program
on this computer warns that it reaches the user's files from any Access
level. The Automation screen's Connectors tab, a Project's "Connectors…"
dialog and the Task header's Connectors control override the default for
their Runs, Tasks or one Task.

The Automation screen has tabs (ADR 0062, THE-281). A header above them
holds the name, edited in place, the Trigger in words with the next Run,
the Enabled switch, Run now, Save and Delete. The tabs are Prompt,
Settings, Connectors and Runs. The Prompt tab is a Markdown editor as tall
as the tab, with a line count and "Open in editor", which opens the prompt
in the user's own editor and takes in each save there as an unsaved edit.
A new Automation opens on Prompt and a saved one on the tab it last showed,
kept in the layout file. A dot on a tab marks unsaved changes there, red
when Save would refuse one. Ctrl+S saves and Ctrl+1 to Ctrl+4 switch tabs.
Leaving with unsaved changes asks whether to save them, discard them or
keep editing.

## Done when

- On KDE Plasma and Hyprland a user can start a Chat and a Cowork task,
  approve a write in Ask mode, change the Access level, see Outputs and find
  an old Task through search.
- Killing and restarting the UI leaves running Tasks untouched.
