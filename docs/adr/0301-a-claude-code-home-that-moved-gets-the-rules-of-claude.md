# A Claude Code home that moved gets the rules of `~/.claude`

Applies to Concierge. Extends [ADR 0018](0018-a-sandbox-shows-what-its-level-reaches-and-nothing-that-runs-later.md), [ADR 0087](0087-tasks-run-on-codex-too-a-harness-per-task.md) and [ADR 0093](0093-a-folder-can-be-attached-read-only-and-the-sandbox-enforces-it.md).

`CLAUDE_CONFIG_DIR` moves Claude Code's home. The sandbox wrote its rules for `~/.claude` only, so a moved home got whatever the directory around it got: writable at Home access or in a Folder, readable under `~/.config`. A Task could plant a hook there that ran outside the sandbox the next time Claude Code started. It couldn't save its transcript, so it couldn't resume.

## Decision

**A Claude Code Task's sandbox gives a moved home the same rules as `~/.claude`, and keeps the rules on `~/.claude` too.** The home is writable, its configuration read-only, other sessions' records fresh, and the Task's transcript writable. Claude Code's file tools can't edit anything in either home.

- `.claude.json` and `.config.json` inside a home are configuration, since Claude Code reads MCP servers, which are commands, from either. This also protects `~/.claude/.config.json` for users who moved nothing.
- A value that is relative or empty, that is the home directory or holds it, or that resolves at or below a startup or secret place changes nothing. Harness homes may still overlap each other.
- A link is followed: the rules go on its target, and the link itself can't be replaced. A home, moved or not and on any Harness, that is a link into a secret or a startup place gets no rules, so it isn't shown.
- The daemon reads the variable from the login shell. When that gives none, it reads its own environment, which Claude Code inherits. It makes the working directory's entry in the moved home before the sandbox starts. Preparation refuses a transcript entry that is a link or resolves outside its Claude home, naming the path. Such entries grant nothing, including for earlier working directories; macOS pins writable entries inside the fresh transcript state.
- When the home holds autostart entries, user services or shell configuration, as `~/.config` does, those stay read-only. The same goes for a moved Codex home.

A home two Harnesses share, or one inside the other's, keeps both Harnesses' configuration:

| Case | Rule |
| --- | --- |
| Claude Code Task, same home as Codex | Codex's configuration is read-only and its history and databases are left out. |
| Claude Code Task, same home as Pi | The home is read-only but for the transcript and the sign-in file. Pi's packages name their own settings files, so no list can hold them. |
| Codex Task, same home as Claude Code | Claude Code's configuration is read-only and its records are fresh, except `sessions`, where Codex keeps its own. |
| The other's home around ours | It is hidden, and ours keeps its rules. |
| The other's home inside ours | It is hidden. |

**On Linux, a new file in a Folder or the Project directory lasts or fails with an error.** bubblewrap builds a directory with a stricter rule below it entry by entry, in a tmpfs, where a new file seems written and is gone with the sandbox. There:

- A directory the Task only reads, such as a program's `node_modules`, is mounted over the directory around it, which stays one bind.
- A directory that directly holds something hidden, a link, a file or a missing path is built entry by entry and sealed.
- A moved home is mounted over too, wherever it lies.

The home directory, `~/.config`, caches and Harness homes are built as ADR 0018 describes.

## Considered options

- **Guard the moved home only.** `~/.claude` still holds settings that a `claude` outside the sandbox loads when the variable isn't set.
- **Unset the variable in the sandbox.** The Task would lose its sign-in and its history.

## Consequences

- If a home the Task writes also holds other things, those are writable at every level, except the startup entries and the secrets. That happens when the variable moves the home to `~/.config`, or when `~/.claude` or `~/.codex` is a link there.
- A relative `CLAUDE_CONFIG_DIR` stays unguarded. Claude Code resolves it against its working directory, which a Task may write.
- When Codex and Pi share one home, a Codex Task can still change Pi's settings there.
- On Linux a new file at the top of a moved home doesn't last, as in `~/.claude`.
- On Linux a Folder that directly holds a link or something hidden takes no new file at its top, and neither does a Folder directly around a home the Task only reads. A file there can be edited in place, but not replaced by renaming another over it.
- On Linux, something outside the sandbox that removes or moves a mounted-over directory takes the mount along until the next start, as for `.git/hooks` (ADR 0018). That includes a directory holding something hidden deeper in a Folder.
- Storage and sync keep reading `~/.claude/projects`.
- Ensemblr doesn't sandbox its Harnesses, so nothing changes there.
