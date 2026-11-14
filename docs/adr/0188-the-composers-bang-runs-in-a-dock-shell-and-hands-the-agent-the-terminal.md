# The composer's `!` runs in a Dock shell and hands the agent the terminal

Asked for by the user: typing `!` and a command in the composer, as in Claude Code, should run that command, but in the Dock, where the user sees it, and point the agent at it to watch. It has to work the same on Claude Code, Codex and Pi. Ensemblr 0.2's docs don't describe it, so the behaviour is decided here.

Claude Code's own `!` runs the command outside any terminal and pastes its output into the conversation. Ensemblr drives Claude Code over stream-json, where a leading `!` is plain text, and Codex and Pi have no such mode at all.

## Decision

**A draft whose text starts with `!` and carries no attachment is a shell command.** The composer says so under the field ("Runs in a new terminal in the Dock. The agent watches it.") and Send's tooltip reads "Run in the Dock". `@`, `#` and `/` open no popup in it, since they are the shell's characters there. A `!` with nothing after it isn't sent. Any other draft is a message as before, a `!` later in the text included.

**Send starts a new Dock Shell with the command typed at it.** The composer asks the daemon for `StartTerminal::Command { line }`: the daemon starts the user's login shell as it starts any Shell, types the line and a return, and broadcasts the focus request `focus_dock_tab` already sends, so every app showing the Workspace opens the Dock on the new tab. The line is the user's own, so it goes through no gate: no heavy-command refusal, no Plan Mode or Read only, as for anything the user types in the Dock. A blank line is refused as an invalid `line`.

**The message the Session gets is that terminal, as an attachment.** Once the terminal has started, the composer sends a message whose text is the command, covered by one chip of a new attachment kind, `terminal`, with the terminal's id in `path` and the command as its name, as a Session chip keeps a Session's id. It goes the way any message goes: a draft tab's opens its Session, and while a turn runs, config.json's follow-up behaviour steers or queues it. The prompt names it `<attached_terminal terminalId="…" command="…"/>`. Clicking the chip shows the terminal in the Dock. The daemon refuses stored text of this kind.

**Every Harness learns to follow it from the Workspace playbook.** The playbook every Workspace audience reads, on all three Harnesses and with each one's tool spelling, says to read the terminal with `read_terminal_output` and again after a short wait, until the shell's prompt follows the command's output or a server says it is ready, then to report how it went and leave the terminal alone. `read_terminal_output` and `list_terminals` now answer `command`, the program in a Shell's foreground as the terminal last saw it (it looks twice a second). Its presence tells an agent on any Harness that a program still runs. Its absence alone doesn't say the command ended: the shell may not have started the line yet, and a shell builtin or a loop typed at the prompt shows none, so the playbook points at the prompt in the output instead.

## Considered options

- **Run the command in the daemon and paste its output into the next prompt, as Claude Code does.** The user asked for the Dock and for the agent to watch. A dev server or a watcher never ends, so its output would never arrive, and the Dock already keeps the output for `read_terminal_output` to read.
- **Leave it to each Harness's own shell mode.** Only Claude Code has one, stream-json doesn't use it, and it runs outside the Dock.
- **A blocking wait on `read_terminal_output`** (a `waitMs` that returns when the foreground program ends). It would spare the agent its polling, but its arguments are held to Ensemblr 0.2's contract (ADR 0107), and every Harness can already wait between reads. The `command` field and the prompt in the output tell it when to stop.
- **The daemon messages the Session when the command ends.** The agent would need no polling, but a second message the user didn't write would land in the Session, steered or queued, and a server that never ends would never send it.

## Consequences

- A message that starts with `!` by accident runs as a command. The cue under the field is what warns the user before Send.
- Each `!` opens a new Dock Shell, which stays after its command ends, as one the user opened would. Closing them is the user's.
- Typing at a shell that hasn't drawn its prompt yet can show the line twice, once echoed by the terminal and once by the shell's line editor. It runs once.
- The daemon types the command into the new shell as soon as the shell starts, before its rc files finish. An rc file that reads stdin, such as one that prompts, can take the line instead of the shell's prompt, and then the command doesn't run as typed.
- The line is typed, not passed to `sh -c`, so it runs in the user's login shell with their aliases and environment, and the user can stop it, run it again or keep working in that shell.
- The message is sent even when the user switches tabs while the terminal starts, and a refused start puts the command back as the tab's draft.
- The daemon flushes the Workspace's detail before the focus, so an app never opens the Dock on a terminal it hasn't heard of and starts a Shell of its own for the empty tab.
- The protocol is at 26: `StartTerminal::Command` is new, and so is the `terminal` attachment kind.
