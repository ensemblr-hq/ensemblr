# Every permission prompt says why, Auto deletes in the Scratch without asking, and Never ask asks nothing

Tasks in Auto stopped to ask often enough that it felt like every other command ([THE-298](https://linear.app/theswisscheese/issue/THE-298)). Auto asks before a permanent delete, and the daemon took a Bash command for a delete when any word in it was `rm`, `rmdir`, `unlink`, `shred`, `srm` or `wipe`, wherever the word stood. That caught Claude cleaning up its own Scratch, an `rm` in a script sent over `ssh`, and a commit message that mentioned `rm`. A prompt didn't say why it asked and nothing recorded it, so nobody could tell which rule fired. [THE-299](https://linear.app/theswisscheese/issue/THE-299) asked for the other end too: a mode for Tasks nobody watches, which never stops to ask.

## Decision

**Approval decides with a reason.** `ApprovalMode::decide` in `concierge-core` returns a `Decision`: go ahead, ask with an `AskReason`, or refuse. A Task asks because of its Approval mode (Ask, before a write, shell command or outbound action), because the call deletes something for good, because it reaches outside the Access level, or because its Connector is set to Ask first. The daemon adds that last one, since only it knows the Connectors. `asks_before` stays as a wrapper.

**Every prompt says why and quotes what made it ask.** `PermissionPrompt` carries `why`, whose `Display` is the sentence both UIs open the prompt with, and `trigger`: the simple command that deletes, the MCP tool's name, or the Connector's title.

**Each prompt is recorded when it ends.** The daemon writes one `PermissionAsked` activity with the tool, the reason, the trigger, what deletes, and how the prompt ended: allowed, allowed for the rest of the Task, refused or withdrawn. Clients get it as a history entry, so the history shows how often each reason fires.

**A deleting program counts only where the shell runs it.** The daemon reads the command roughly as a shell would. It looks at the first word of each simple command and pipeline step, the word after `sudo`, `env`, `xargs`, `exec` and a few other prefixes, commands inside subshells, groups and command substitutions, and the script given to `sh -c` or `eval`. A word in a string, a path or an argument doesn't count, and neither does a script sent over `ssh`. `find -exec rm` counts as `rm`.

**A delete of nothing but the Task's Scratch is a shell command.** When every path a delete touches is known and inside the Scratch, `.work` included, the daemon sorts the call as a shell command. Auto goes ahead, and Ask asks as it would about any command. A path with a variable, a command substitution, input from `xargs`, or a `cd` the daemon can't follow is unknown, and so is a path whose real location, symlinks resolved, is outside the Scratch. Deleting the Scratch itself still asks. Relative paths resolve against the directory `claude` runs in, following any literal `cd` earlier in the same command. The daemon sets `CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR=1` so Claude Code goes back to that directory after every Bash call.

**"Allow for the rest of this Task" allows one program or tool.** A permanent-delete prompt in Auto offers it. Allowing an `rm` lets every later `rm` in the Task go ahead; `find -delete`, `git clean`, `rsync --delete` and each MCP tool are allowed separately. The daemon rebuilds the allowed set from the Task's recorded prompts when the Task's actor starts, so it survives a restart and holds on every Machine. Ask doesn't offer it, because the command would still ask there as a shell command.

**Never ask is a third Approval mode.** Anything inside the Access level goes ahead, permanent deletes included. Anything outside it is refused and Claude is told why, the way a call to a Connector that is Off is refused. Never ask removes questions; it never widens the Access level. The daemon keeps answering every permission request itself rather than starting `claude` with `bypassPermissions`, so Off Connectors and the Access level still apply. Connectors set to Ask first still ask, since the user chose that per Connector. Claude's Questions and Computer use's consent and kill switch aren't permission prompts and show as before. Switching to Never ask during another Task's Computer use session is refused, as switching to Auto is (ADR 0022).

**Picking Never ask is confirmed.** The Task header, the Automation screen and the defaults in Settings ask in plain words before they switch, and the header shows the mode in the theme's warning colour while it is on. The CLI asks the same question on a terminal and wants `--yes` otherwise. A Task below Full access can't switch anything to Never ask through the CLI, because it can't reach the daemon's socket (ADR 0036).

**The log reads a mode it doesn't know as Ask.** `StoredApprovalMode` gets an `Unknown` that reads as Ask, the mode that asks most, so from this version on a Machine never asks less than the user chose when a newer one adds a mode. A Machine on a build from before this change can't read `never_ask` at all; with no release out yet, none runs one. A recorded prompt whose reason or outcome it doesn't know is left out of the history. The wire needs nothing like it: the daemon accepts only clients on its own protocol version (ADR 0003), now 28.

## Considered options

- **Keep reading every word of a command and only exempt the Scratch.** The `ssh` and quoted-string false alarms would stay.
- **A full shell parser crate.** Bash's grammar is far larger than this check needs, and the check stays a heuristic either way: `python -c` deletes with no deleting program in sight. The sandbox is what bounds a Task (ADR 0004).
- **Trusting relative paths without resetting the shell's directory.** Claude Code keeps a `cd` from one Bash call to the next, so `rm -rf .work` could mean some other folder's `.work`.
- **Allowing every permanent delete for the rest of the Task, or only the identical command.** The first gives one click too much reach. The second stops almost no repeats.
- **Naming the mode Full, Unattended or Don't ask.** Full would read as Full access. Unattended says when to use the mode, not what it does. Don't ask means the same as Never ask and reads softer.
- **Asking about calls outside the Access level in Never ask.** That is the stop the mode exists to remove, and refusing keeps the Access level a limit.
- **Starting `claude` with `bypassPermissions` in Never ask.** Claude Code would stop asking the daemon, and Off Connectors and the rule against Bash at Sandboxed would stop applying.

## Consequences

- An Auto Task that cleans up its Scratch, or whose command mentions `rm` only as an argument, no longer asks.
- Every Bash call starts in the Task's working directory. A Claude that runs `cd` in one call and works relative to it in the next has to `cd` again; Claude Code tells it when it resets.
- The history gets one line per prompt. A Task in Ask records one for nearly every command it runs.
- A delete whose paths the daemon can't place still asks in Auto. So does a program the reader doesn't know that gets a deleting program's name as an argument, as `nix develop -c rm` or `parallel rm` does, unless the program only prints or searches, like `echo`, `man` or `grep`.
- The reader stays a heuristic. It misses a program name built at run time (`$RM`, `$'\x72m'`, `/bin/r?`), a command that makes a symlink and deletes through it in one go, and a `cd` that `CDPATH` sends somewhere else. It checks paths on disk while the actor decides, so a command naming a path on a mount that has stopped answering holds that Task until the mount answers.
- An Automation in Never ask deletes files for good with nobody watching. Past the Access level, the confirmation when it is picked is the only guard.
- The daemon and its clients move to protocol version 28.
