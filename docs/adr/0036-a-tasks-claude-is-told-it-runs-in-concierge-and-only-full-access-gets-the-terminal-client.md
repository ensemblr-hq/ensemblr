# A Task's `claude` is told it runs in Concierge, and only Full access gets the terminal client

Until now the only Concierge text in a Task's system prompt was the Scratch sentence from ADR 0014. Claude didn't know it ran in Concierge, which Project the Task belonged to, what its Access level allowed, or that the terminal client `concierge` could make an Automation. Asked for one, a fresh Task would say it couldn't, or set up a systemd timer. It also called AskUserQuestion, which Concierge doesn't show yet ([THE-257](https://linear.app/theswisscheese/issue/THE-257)). [THE-258](https://linear.app/theswisscheese/issue/THE-258) asked for a prompt that fixes this.

## Decision

**The appended system prompt describes Concierge and the Task.** `task::prompt` in the daemon builds it, and every `claude` starts with it, the warm spare's included. It has five parts, in this order:

1. One paragraph on what Concierge, a Project, an Automation, a Trigger and a Run are.
2. At Full access, the terminal client: the command that runs it, that it drives Tasks, Projects, Automations and their Runs, that `--help` says how, and that an Automation is made with `automation create` rather than cron or a systemd timer. Below Full access, one sentence instead: the Task can't drive Concierge, so the user makes those changes in the app.
3. AskUserQuestion isn't shown yet, so Claude asks in plain text. This sentence goes once THE-257 lands.

   Update (ADR 0038): THE-257 landed and the sentence is gone. Concierge shows Claude's Questions, so the prompt has the other four parts.
4. The Scratch rule from ADR 0014. Update (ADR 0057): it also asks Claude to keep the files only it needs in the Scratch's `.work` folder, and to point a tool that lets it choose its output folder there.
5. The Task's own values, one per line: its id, its Project's name and id, its Access level and what that reaches, its Approval mode and what that asks about, its Grants, its Scratch, and for a Run, the Automation's name and id and what started the Run. A webhook's secret never appears.

The first four parts are the same for every Task at one Access level, so they come first and as much of the prompt as possible stays cacheable from one Task to the next. Claude Code puts text of its own before it that already differs between Tasks, such as the working directory, so the gain is smaller than the ordering suggests. The prompt points at `--help` and doesn't copy the help text, so it can't drift from the client. A Chat at Full access gets under 1,300 characters, about 300 tokens, and a test holds it there. A Run in a Project with Grants comes to about 400 tokens.

**Only Full access is offered the terminal client.** Below Full access the sandbox leaves out the socket's directory (it is one of the `private` places) and its seccomp filter refuses every Unix socket (ADR 0017). The escape test `other_tasks_and_the_daemon_are_out_of_reach_below_full_access` in `concierge-sandbox` checks the socket at every level. A Task at Sandboxed, Folder or Home access can't run `concierge automation create --access full --auto` to get more than its level, and its prompt doesn't suggest it. At Full access the Task acts as the user (ADR 0004) and can run anything the user can, so the daemon doesn't compare what the client asks for with the Task it may come from. It couldn't anyway: a connection to the socket doesn't say which Task opened it.

**The daemon finds the client next to its own binary**, as it finds `concierge-sandbox-init`. When the login shell's `PATH` finds that same file, Tasks are told to run `concierge`; otherwise they get its full path, quoted for the shell where needed. The AppImage needs the full path, because its `concierge` lives inside the mounted image and on no `PATH`. With no client beside the daemon, a Task at Full access gets the "can't drive Concierge" sentence too. `just daemon-start` now builds `concierge-cli`, so a development daemon has one.

**A Run is found from the store.** Migration 7 gives the `runs` table a `task` column, filled in when the projections rebuild at fold version 8. `Reader::run_of_task` and `Reader::automation` read what the prompt needs. A Run whose Automation was deleted since says so.

**The prompt is rebuilt when the Task's own settings change.** `claude` already starts again after a change of Access level, Grant, Project or Folders. An Approval mode change and a Project rename now mark the running `claude` stale in the same way, so it starts again, resuming its session, before the next message. A turn in progress finishes with the prompt it started with. A Run's line shows its Automation as it was when `claude` started: renaming the Automation, changing its Trigger or deleting it doesn't restart a Run, since a Run rarely gets messages after its first turn.

**The warm spare is started for the Approval mode a new Chat starts in.** The prompt names the mode, so a spare started for Ask no longer fits a Chat in Auto; this replaces what ADR 0032 says about the spare. The spare reads the remembered mode (ADR 0032) when it starts, and the check it already runs every 10 seconds replaces it once that mode changes. A Chat created between a change and the next check starts its own `claude`, like any Chat that doesn't fit the spare. So does a Chat that names another mode outright, such as `concierge chat --auto` while Ask is remembered; it leaves the spare running for the next Chat.

## Considered options

- **Leaving the Approval mode out of the prompt.** A mode change and the spare would work as before. The daemon applies the mode, not Claude, so an out-of-date value would do no harm, but Claude couldn't plan around approvals it doesn't know about, and THE-258 asks for the mode.
- **Telling a running `claude` about a mode change in a message.** That puts daemon text into the Task's history, which ADR 0023 turned down for the Scratch for the same reason.
- **Having the daemon refuse an Automation that reaches further than the Task asking for it.** No Task below Full access can reach the socket, and a Task at Full access is the user. The check would also need the daemon to know which Task a connection comes from.
- **Copying `concierge --help` into the prompt.** It runs to hundreds of tokens and goes out of date with every new command.
- **Offering the client at every level and letting the sandbox stop it.** A Task below Full access would try it, fail, and spend a turn finding out why.

## Consequences

- An Approval mode change or a Project rename costs a `claude` restart before the next message: about two seconds, the user's MCP servers and `SessionStart` hooks once more, and a turn whose prompt isn't cached. A Folder change already cost the same.
- The restart ends a Computer use session the Task holds (ADR 0022), so switching to Ask during one means Claude asks for consent again after the next message. Switching to Auto is refused during a session anyway.
- Project and Automation names, and a watched Folder's path, go into the prompt in double quotes with line breaks escaped, so a name can't pass for a line of the prompt.
- A Chat whose request names an Approval mode other than the remembered one doesn't take the spare.
- Every `claude` starts with 300 to 400 tokens of Concierge text where it had about 40.
- "Can't drive Concierge" below Full access is about the daemon's socket. At Home access, whose network is open, a Task may still reach the local webhook on `127.0.0.1` (ADR 0021), which starts a Run of an existing Automation only with that Automation's secret and can't make one. That was so before this change.
- The daemon's tests give their fake `claude` a terminal client, so Tasks at Full access in them see the paragraph that offers it.
