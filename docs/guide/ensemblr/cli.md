# The ensemblr command line

`ensemblr` is a terminal client for the same daemon the app talks to. It covers Projects, Workspaces, Sessions, terminals, review, settings, integrations, automations and the Fleet, and it is the way to drive a Machine that has no window, such as a server you reach over `ssh`.

The CLI has no logic of its own. Each command asks the daemon for something, prints the answer and exits. Closing the terminal never stops a Session: the daemon keeps running it.

Agents can't use the CLI. When an agent's shell, a script it wrote or a job it queued runs `ensemblr`, the daemon refuses the connection and the command says that agents reach Ensemblr through its control tools. Terminals you open yourself, in the Dock or anywhere else, work as usual.

Some things only the app does. Moving a Workspace to another Environment (**Move to…**) has no CLI command; see [Environments](environments.md#move-a-workspace).

## Running it

```
ensemblr [--socket PATH] <command> [arguments]
ensemblr --version
ensemblr <command> --help
```

On a Mac, the command is inside the app bundle, at `/Applications/Ensemblr.app/Contents/MacOS/ensemblr-cli`. To call it `ensemblr`, add an alias to your shell's startup file, such as `~/.zshrc`:

```sh
alias ensemblr=/Applications/Ensemblr.app/Contents/MacOS/ensemblr-cli
```

A symbolic link in a folder on your `PATH` works too: the command follows it to the file in the app. `Contents/MacOS/ensemblr` starts the app, though, so replace an older alias or link that points to it.

`ensemblr --version` prints the version, the build's channel and who owns updates. `--help` works at every level and lists the subcommands and flags that command takes.

| Flag | Applies to | What it does |
| --- | --- | --- |
| `--socket PATH` | Every command except `daemon pipe` | Talk to the daemon listening on this socket instead of the one the places resolve to (see below). No daemon is started for it. |
| `-V`, `--version` | Top level | Print the version and exit. |
| `-h`, `--help` | Everywhere | Print usage. |

### Naming things

Wherever a command takes a Project, a Workspace or a Session, you can give its name, its id, or the start of its id.

- A name matches without regard to case, and a name beats an id that merely starts with what you typed.
- If several match, the command stops and asks for the id. If none match, it says so and names the listing command that shows them.
- A Workspace can be live or archived. A Session is named by its tab's name or its id, in any Workspace.

### Output

- The answer goes to standard output. Progress notes, confirmations and warnings go to standard error, so `ensemblr project list --json | jq` stays clean.
- Every listing takes `--json` and prints the daemon's own values, indented. Other commands that print a record take it too, as the tables below show. Without `--json` you get plain text, one record per line.
- Text that came from an agent or a repository is cleaned of control characters when your terminal is the destination, so it cannot repaint the screen. Piped output is left as it is, so a patch or a plan round-trips.
- A reader that stops early, such as `head`, is not an error.

### Exit codes

| Code | Meaning |
| --- | --- |
| 0 | The command did what it was asked. |
| 1 | The command failed. The message follows `ensemblr:` on standard error. |
| 2 | Usage error. The command could not run as typed, or `pr merge` was run without `--yes`. See below for what had already happened. |

A usage error comes from one of two places:

- The command line itself. A missing argument, a conflicting argument or an unknown flag is caught while the line is parsed, before the command contacts the daemon.
- The command, after it has connected. Every command except `daemon stop` and `daemon logs` connects first. A value the command checks itself, such as a commit id that is not a full id, a line number below 1 or an unknown setting key, exits 2 after that connection. So does a Project, Workspace or Session name that matches nothing or several things, because the command asks the daemon for its list to resolve it. These requests only read. Nothing is changed.

`pr merge` without `--yes` also exits 2. It asks the daemon for the merge preview, prints it, says `nothing merged; pass --yes to merge` and merges nothing.

`session send --wait` exits 1 when the turn failed or was stopped, or the Session closed under it. `daemon logs --follow` exits 1 when `tail` fails. `setup --recheck` exits 1 when the checks don't finish in time.

## How it finds the daemon

Every command connects to the daemon first, except `daemon stop` and `daemon logs`, which only look for one.

1. It works out the socket from the places (next section), or takes `--socket`.
2. If a daemon answers, it uses it.
3. If nothing is listening and you did not pass `--socket`, it starts the daemon and waits up to ten seconds for it to answer. It looks for `ensemblr-daemon` next to the `ensemblr` executable (next to the file, when you run it through a symbolic link), then on `PATH`.
   - On macOS, inside the app bundle, it starts the app's launchd agent, so the daemon belongs to the system and outlives the command.
   - On Linux, an installed Ensemblr starts its systemd user unit when there is one.
   - Otherwise it launches the daemon detached, with its standard streams closed. The daemon puts itself in its own session and keeps running after the command exits.
4. If two commands start at once, the second daemon exits quietly and both commands use the first.

If the daemon cannot start, the error says why. When the daemon refused to start on its own, the reason it wrote down is part of the message.

With `--socket`, a missing daemon is an error, not a start. This is how you point the CLI at another daemon on the same Machine.

## Places and `ENSEMBLR_DIRS`

The CLI, the daemon and the app all resolve the same places, so they agree on where things live. There are four places.

| Place | Holds |
| --- | --- |
| Root | Cloned Projects in `repos/`, Workspaces' worktrees in `workspaces/`, Child worktrees in `worktrees/`, archived contexts in `archived-contexts/`. |
| Config directory | `config.json` (see [Settings](settings.md)). |
| Data directory | The store (`store.sqlite3`), the daemon's log (`daemon.log`), the Environment's id and the app's own view state. |
| Socket | The daemon's `daemon.sock`. |

Two files sit beside the socket: `control.json`, which the Ensemblr Bridge uses to let Concierge reach Ensemblr, and `fleet.sock`, the tunnel the app's Fleet route connects to.

Defaults, with no variable set:

| Place | Default |
| --- | --- |
| Root | `~/Ensemblr` |
| Config, Linux | `$XDG_CONFIG_HOME/ensemblr`, or `~/.config/ensemblr` |
| Data, Linux | `$XDG_DATA_HOME/dev.ensemblr.app`, or `~/.local/share/dev.ensemblr.app` |
| Socket, Linux | `$XDG_RUNTIME_DIR/ensemblr/daemon.sock` |
| Config and data, macOS | `~/Library/Application Support/Ensemblr` |
| Socket, macOS | `daemon.sock` in that folder |

On Linux, when `XDG_RUNTIME_DIR` is unset (as in some `ssh` sessions) the runtime directory falls back to `/run/user/<uid>`.

Variables move a place:

| Variable | Moves |
| --- | --- |
| `ENSEMBLR_DIRS` | All four places under one directory. |
| `ENSEMBLR_ROOT` | The root. |
| `ENSEMBLR_CONFIG_DIR` | The config directory. |
| `ENSEMBLR_DATA_DIR` | The data directory. |
| `ENSEMBLR_SOCKET` | The socket. |

`ENSEMBLR_DIRS=/tmp/e` lays everything out as `/tmp/e/root/`, `/tmp/e/config/`, `/tmp/e/data/` and `/tmp/e/run/daemon.sock`. The paths are short on purpose, so the socket path fits the operating system's limit. A variable for one place beats `ENSEMBLR_DIRS` for that place. An empty variable counts as unset, and a relative path is an error (`... is not an absolute path`). A daemon the CLI starts is told the resolved places, so it listens where the CLI looks. Set the variables the same way for every command that should share a daemon.

Use a separate `ENSEMBLR_DIRS` to run a second, throwaway copy of Ensemblr next to your real one. Set `ENSEMBLR_KEYRING_SERVICE` too (the default is `ensemblr`), so the copy keeps its sign-ins apart from the real one's.

## Projects

A Project is a git checkout Ensemblr tracks. See [Workspaces](workspaces.md).

| Command | What it does |
| --- | --- |
| `ensemblr project add <PATH>` | Open an existing checkout as a Project, in place. Relative paths are taken from where you run the command. |
| `ensemblr project add --clone <OWNER/REPO\|URL>` | Clone a repository with `gh` into the root's `repos/` folder and add it. Needs `gh` signed in. |
| `ensemblr project list` | List Projects. |
| `ensemblr project remove <PROJECT>` | Forget a Project that has no live Workspaces. Its files stay on disk. |

`project add` needs a path or `--clone`, never both. `project add` and `project list` take `--json`.

```
ensemblr project add ~/code/bach
ensemblr project add --clone ensemblr-hq/ensemblr --json
```

## Workspaces

| Command | What it does |
| --- | --- |
| `ensemblr workspace create <PROJECT>` | Create a Workspace: a worktree on a new branch cut from the Base branch, or on an existing branch, pull request, merge request or issue. |
| `ensemblr workspace list` | List live Workspaces. |
| `ensemblr workspace rename <WORKSPACE>` | Rename a Workspace, its branch, or both. |
| `ensemblr workspace mode <WORKSPACE> <MODE>` | Set the Workspace's Permission mode. |
| `ensemblr workspace archive <WORKSPACE>` | Remove the worktree and keep the changes, `.context/` and the Files to copy. Other ignored files are deleted. Prints how much space it freed. |
| `ensemblr workspace restore <WORKSPACE>` | Put an archived Workspace's worktree and changes back. |
| `ensemblr workspace delete <WORKSPACE> --yes` | Delete the Workspace for good: its archive, its worktree and the branch it cut. An adopted branch stays. |

`workspace create` flags:

| Flag | What it does |
| --- | --- |
| `--branch <BRANCH>` | Adopt this existing branch. |
| `--duplicate` | With `--branch`, cut a new branch from its tip instead of adopting it. The new branch merges back into the original. Needs `--branch`. |
| `--pr <NUMBER>` (alias `--mr`) | Adopt this pull request's or merge request's head branch. For one from your fork or from the parent repository, cut a branch at its head. |
| `--issue <NUMBER\|URL>` | Cut a branch for a GitHub or GitLab issue number, or for a link to an issue in a connected Kaneo account. The branch is named after the issue's title. |
| `--linear <IDENTIFIER>` | Cut a branch for this Linear issue, such as `TSC-419`, looked up in every connected Linear account. |
| `--base <BRANCH>` | The Base branch. Defaults to the source's, or the Project's. |
| `--name <NAME>` | The Workspace's name. Defaults to a generated one. |
| `--prompt <TEXT>` | The first prompt, which names the Workspace until you do. |
| `--json` | Print the Workspace as JSON. |

`--branch`, `--pr`, `--issue` and `--linear` are mutually exclusive, with one exception: `--branch` plus `--duplicate`. With none of them, the Workspace is cut from the Project's default branch.

The CLI does not create a Workspace for a pull request that comes from someone else's repository. It exits 2 and tells you to agree to running that code in the app, under **Create Workspace from…**.

`workspace list` flags: `--project <PROJECT>` limits it to one Project, `--archived` lists archived Workspaces instead of live ones, `--json` prints JSON.

`workspace rename` takes `--name <NAME>`, `--branch <BRANCH>`, or both, and needs at least one. After a rename Ensemblr stops renaming the Workspace on its own. An adopted branch keeps its name.

`workspace mode` takes one of these words:

| Word | Permission mode |
| --- | --- |
| `trusted` | Workspace trusted: agents act inside the Workspace. |
| `approval` | Approval required: every write asks. |
| `read-only` | Read only: writes are refused. |
| `default` | Use the setting in `config.json`. |

`workspace delete` refuses to run without `--yes`.

```
ensemblr workspace create bach --issue 214
ensemblr workspace create bach --branch main --duplicate --name spike
ensemblr workspace mode spike read-only
```

## Sessions

A Session is one agent's saved work in a Workspace, run by Claude Code, Codex, Pi or Muse Code. See [Sessions](sessions.md).

| Command | What it does |
| --- | --- |
| `ensemblr session list` | List every Session: id, Harness, model, state and name. |
| `ensemblr session open <WORKSPACE>` | Open a Session in a live Workspace. The model decides the Harness. |
| `ensemblr session send <SESSION> <TEXT>` | Send a message. |
| `ensemblr session stop <SESSION>` | Stop the turn that is running. Its queue is held. |
| `ensemblr session close <SESSION>` | Stop the Harness and drop the queue. Prints how many queued messages went with it. |
| `ensemblr session log <SESSION>` | Print the timeline, newest last. |
| `ensemblr session branch <SESSION> <SEQ>` | Branch at one of the Session's prompts: a new Session that keeps everything before it. |
| `ensemblr session approve <SESSION> <REQUEST>` | Allow a permission request. |
| `ensemblr session deny <SESSION> <REQUEST>` | Deny a permission request. |

`session list`, `open` and `log` take `--json`.

`session open` flags:

| Flag | What it does |
| --- | --- |
| `--model <MODEL>` | A model as `ensemblr model list` names it. Defaults to the one in `config.json`. |
| `--thinking <LEVEL>` | `low`, `medium`, `high`, `xhigh` or `max`. |
| `-m`, `--message <TEXT>` | The first message. |
| `--afk` | Open the Session in AFK mode, before its first turn. Cannot be combined with `--plan`. |
| `--plan` | Open the Session in Plan Mode, before its first turn. |
| `--json` | Print the Session as JSON. |

`session send` flags:

| Flag | What it does |
| --- | --- |
| `--steer` | Send the message into the running turn, whatever `config.json` says about messages sent mid-turn. |
| `--wait` | Print what the Session says until its turn ends or it waits for you. Exit 1 if the turn failed or was stopped. |
| `--attach <PATH>` | Attach a file or folder before the message. Repeat the flag for several. A path inside the Workspace is referenced where it is. A file outside it is copied into the Workspace when it is up to 10 MB and referenced by its absolute path when it is larger. A folder outside the Workspace is refused and the command fails; link it with `ensemblr link` instead. See [Attachments](sessions.md#attachments). |

Without `--steer`, a message sent while a turn runs is steered, queued or refused, as `config.json` says. The command prints which one happened: "Sent; a turn started.", "Sent into the turn that runs.", "Queued for the next turn." or "Refused: a turn runs."

`session log` flags: `--limit <N>` is the most entries (default 100), `--before <SEQ>` shows only entries before that one, `--json` prints JSON. The first column of each line is the entry's number, which is the `SEQ` that `session branch` takes. A permission request in the log shows the exact `session approve` command to run.

`session approve` takes `--for-session` to allow calls like it for the rest of the Session. `session deny` has no such flag.

`ensemblr harness list` shows each Harness (Claude Code, Codex, Pi, Muse Code), whether it is ready and which program it runs. `ensemblr model list` shows the models by provider, with `(default)` on the default. Both take `--json`.

```
ensemblr session open bach --model opus --thinking high -m "Fix the flaky test in auth"
ensemblr session send bach-chat "Also check the logout path" --wait
ensemblr session approve bach-chat perm-1 --for-session
```

## Agent controls

These commands set the modes in [Agent modes](agent-modes.md), restore [checkpoints](sessions.md), link directories and run the compute queue described in [Orchestration](orchestration.md).

| Command | What it does |
| --- | --- |
| `ensemblr mode <SESSION> <plan\|afk\|off>` | `plan` turns Plan Mode on and AFK off. `afk` turns AFK on and Plan Mode off. `off` turns both off. |
| `ensemblr plan show <SESSION>` | Print the Session's plan. |
| `ensemblr plan approve <SESSION>` | Approve the plan: Plan Mode turns off and a turn implements it. |
| `ensemblr plan refine <SESSION>` | Ask for changes. Then send the Session what to change. |
| `ensemblr plan handoff <SESSION> [--model <MODEL>]` | Hand the plan to a new Session in the same Workspace, on the same model unless you name another. Prints the new Session's id. |
| `ensemblr checkpoint list <WORKSPACE>` | List checkpoints, newest first. Each turn takes one as it starts, except a turn in a Child worktree, which has none. |
| `ensemblr checkpoint restore <WORKSPACE> <TURN> [--branch]` | Put the files back to before that turn, as unstaged changes. The output says how to undo it. `--branch` also branches the conversation there. |
| `ensemblr link <SESSION> [DIR...]` | Set the Session's linked directories. Directories are absolute, or relative to where you run the command. With none, it clears them. |
| `ensemblr queue list` | List compute queue jobs. |
| `ensemblr queue cancel <JOB>` | Cancel a job. |
| `ensemblr queue start-now <JOB>` | Start a queued job now. |

`checkpoint list` and `queue list` take `--json`. If a turn is running when you change linked directories, the command says they apply on the next send.

## Terminals

See [Terminals and scripts](terminals.md).

| Command | What it does |
| --- | --- |
| `ensemblr terminal list <WORKSPACE>` | List the Workspace's terminals: id, what it runs, its state, its port, whether it waits at a password prompt, and its title. `--json` for JSON. |
| `ensemblr terminal start <WORKSPACE>` | Start a terminal. Needs exactly one of `--shell`, `--setup` or `--run`. |
| `ensemblr terminal stop <TERMINAL>` | Stop a terminal by its whole id, as `terminal list` prints it. `--close` also removes its tab. |
| `ensemblr terminal snapshot <TERMINAL>` | Print the last lines of the terminal with this whole id. |

`terminal start` flags:

| Flag | What it does |
| --- | --- |
| `--shell` | A shell. |
| `--setup` | The setup script. |
| `--run [NAME]` | A run script: the default one without a name. |
| `--restart` | With `--run`, stop the run script that is already running first. |
| `--json` | Print the terminal as JSON. |

`terminal snapshot` flags: `--lines <N>` counts from the end (default 100), `--ansi` keeps the colours.

```
ensemblr terminal start bach --run check
ensemblr terminal snapshot 0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e --lines 40
```

## Reviewing changes

See [Review](review.md). These commands are small on purpose: enough to read a diff, leave a comment and merge from a script.

| Command | What it does |
| --- | --- |
| `ensemblr changes <WORKSPACE>` | List changed files with their status and added and removed line counts. |
| `ensemblr diff <WORKSPACE> <PATH>` | Show one file's diff. |
| `ensemblr comment add <WORKSPACE> <AT> <TEXT>` | Add a review comment on a file, or a line of it. Prints the comment's id. |
| `ensemblr comment list <WORKSPACE>` | List comments with their id, place, author and first line, then the to-dos with a tick box and their text. |
| `ensemblr comment resolve <WORKSPACE> <ID>...` | Resolve comments. Reports each id as `resolved` or `not found`. |
| `ensemblr pr status <WORKSPACE>` | Refresh from GitHub or GitLab, then show the pull request or merge request, its checks and the git status. |
| `ensemblr pr push <WORKSPACE>` | Push the branch. Says when it also set the upstream. |
| `ensemblr pr merge <WORKSPACE>` | Preview a merge, or perform it with `--yes`. |

`changes` and `diff` choose which changes with two flags. By default they show all changes of the Workspace.

| Flag | What it does |
| --- | --- |
| `--uncommitted` | Only what is not committed. |
| `--commit <COMMIT>` | One commit against its first parent. Needs the full commit id. Cannot be combined with `--uncommitted`. |

`changes` takes `--json`. `diff` prints the daemon's diff as JSON by default. With `--patch` it prints patch text instead, which refuses a binary file, a file too big for a full patch, and a file that is not UTF-8 text (use `git diff` for those).

`comment add` takes `PATH` or `PATH:LINE` as `<AT>`, counting lines from 1. The comment goes on the new side of the file. `comment list` takes `--json`.

`pr merge` flags:

| Flag | What it does |
| --- | --- |
| `--method <METHOD>` | `squash`, `merge` or `rebase`. Without it: `merge` when the commits must keep their ids, else `squash`. If they must and the repository forbids merge commits, `--yes` merges nothing and exits 2. |
| `--admin` | Merge despite failing or pending checks, where the repository's policy allows. |
| `--yes` | Actually merge. Without it, the command prints what would happen (checks, unresolved comments, open to-dos, conflicts, blockers and the close-out) and exits 2. |

`pr status` takes `--json`.

```
ensemblr changes bach --uncommitted
ensemblr diff bach src/auth.rs --patch > auth.patch
ensemblr comment add bach src/auth.rs:42 "This should check the expiry first"
ensemblr pr merge bach --method squash --yes
```

## Settings and setup

See [Settings](settings.md).

| Command | What it does |
| --- | --- |
| `ensemblr config get [KEY]` | With no key, every setting and where its value comes from. With a key, that setting's value. Keys are dotted, such as `app.general.sendShortcut`. `--json` prints JSON. |
| `ensemblr config set <KEY> [VALUE]` | Change a setting through the daemon's one writer. The value is JSON; a bare word is taken as a string, so `dark` means `"dark"`. With no value, the setting is removed and its default fills in. |
| `ensemblr config path` | Print where `config.json` is. |
| `ensemblr setup` | Print the setup checks and whether Ensemblr is ready (a Harness is ready). |
| `ensemblr diagnostics` | Print the diagnostics bundle, for a bug report. Redaction can miss things, so [read it before you share it](settings.md#diagnostics). |
| `ensemblr open-in <WORKSPACE> [TARGET]` | With no target, list the editors, terminals and file managers found (the primary one is marked `*`). With a target's id, open the Workspace's folder in it. |

In `config get`, a setting that comes from `config.json` is marked `(config.json)`, one the daemon holds locked `(locked)`, and problems in the file print as `warning:` lines.

`setup` flags: `--recheck` runs the checks again first, `--json` prints JSON. It waits up to 30 seconds for running checks. Each check line shows `passed`, `warning`, `failed`, `pending`, `running` or `not used`, and the fixes underneath. The CLI never installs or signs in for you: it prints the command to run.

`diagnostics --save` prints the path where the bundle was saved instead of its text.

```
ensemblr config get app.general.sendShortcut
ensemblr config set app.general.sendShortcut     # remove it: the default fills in
ensemblr setup --recheck
```

## Integrations

See [Integrations](integrations.md). A secret's value is read from standard input and never from the command line, so it cannot show up in `ps` or your shell history. On a terminal the input is hidden.

| Command | What it does |
| --- | --- |
| `ensemblr linear connect` | Connect a Linear organization. It prints a page to open, waits up to five minutes while you sign in and pick the organization, then says which one connected. Connecting again gets new tokens. |
| `ensemblr linear accounts` (alias `list`) | List the connected Linear accounts. `--json` for JSON. |
| `ensemblr linear disconnect <ACCOUNT>` | Revoke the account's token and forget its cached issues. `<ACCOUNT>` is an id, an organization's name or its URL key. Two matches are refused. |
| `ensemblr linear open [--issue ID] [--work-dir DIR]` | Open a Linear issue in the app, as Linear's **Work on issue → Custom script** does: a Workspace, selected, with the issue in a draft. `--issue` defaults to the `LINEAR_ISSUE_IDENTIFIER` environment variable and `--work-dir` to `LINEAR_WORK_DIR`; a variable that is empty counts as absent, and a relative folder is taken from the current directory. It brings the app forward, starting it if needed: `open -a` on the `.app` that holds the command on macOS, the AppImage or the `ensemblr-app` beside the command on Linux. Exits 0 when the issue opened and 1 with the reason when it was refused. See [Work on issue from Linear](integrations.md#work-on-issue-from-linear). |
| `ensemblr linear setup-script [--replace]` | Write Ensemblr's `openIssue` entry in Linear's `~/.linear/coding-tools.json`, then print the file's path and what it holds. It keeps every other key. It refuses to replace another program's command unless you give `--replace`, and then copies the file to `coding-tools.json.bak` first; it writes nothing when the entry is already this install's. A file that isn't valid JSON is refused and left alone. |
| `ensemblr kaneo connect` | Connect a Kaneo account with an API key, read from standard input or a hidden prompt. `--address <ADDRESS>` is the address you open in the browser (default `https://cloud.kaneo.app`). `--api-address <API_ADDRESS>` is for an instance that serves its API somewhere else. |
| `ensemblr kaneo accounts` (alias `list`) | List the Kaneo accounts on this Machine with their id, address, user and state. `--json` for JSON. |
| `ensemblr kaneo disconnect <ACCOUNT>` | Disconnect the account with this id, as `kaneo accounts` shows it. |
| `ensemblr infisical list` (alias `ls`) | List the Machine Identities on this Machine. `--json` for JSON. |
| `ensemblr infisical add <INSTANCE> <CLIENT_ID>` | Add a Machine Identity. `<INSTANCE>` is `us`, `eu` or an address like `https://...`. The client secret comes from standard input. It logs in first and keeps the secret in the keyring only if that worked. `--label <LABEL>` names it (the instance's host by default). |
| `ensemblr infisical check <ACCOUNT>` | Log a Machine Identity in again and say how it went. It takes a label, an id or the start of an id. |
| `ensemblr infisical remove <ACCOUNT>` (alias `rm`) | Forget a Machine Identity, its secret and its kept values. |
| `ensemblr infisical projects` | List the projects every Machine Identity reaches, with their environments. `--json` for JSON. |
| `ensemblr secrets list` (alias `ls`) | List Secret rows: names and lengths, never values. `--json` for JSON. |
| `ensemblr secrets set <NAME>` | Set a Secret row. The value comes from standard input. |
| `ensemblr secrets remove <NAME>` (alias `rm`) | Remove a Secret row. |
| `ensemblr secrets use-file-store` | Keep secrets in a file in the data directory because this Machine has no keyring, a server with no desktop session for example. The file is readable only by your user but is not encrypted by a login. Asks first unless `--yes`; with no terminal to ask on, it refuses and exits 2. |
| `ensemblr issues` | List the Backlog's Tracker issues: identifier, source and title. `--refresh` asks every source again first. `--json` for JSON. |

`secrets list`, `set` and `remove` act on the app's rows by default. `--project <PROJECT>` or `--workspace <WORKSPACE>` choose that scope's rows instead (not both). A source that failed to refresh says so on standard error, and `issues` still lists its cached issues.

```
printf '%s' "$TOKEN" | ensemblr secrets set API_TOKEN --project bach
ensemblr infisical add eu 7f3c... --label work < secret.txt
printf '%s' "$KANEO_KEY" | ensemblr kaneo connect
```

## Automations

An automation is a command, or an issue pickup, that a Project's Base branch declares and the daemon runs on an interval once you turn it on. Only you turn one on or off, or run it: agents have no control tool for it. Every command below except `limit` and `machine` takes `--project <PROJECT>`, which is required. `machine set` and `machine follow` also take it, to name repositories.

| Command | What it does |
| --- | --- |
| `ensemblr automation list --project <PROJECT>` | List the Project's automations with their kind (`command`, `pickup` or `batch`), state (`off`, `on`, `changed` or `failing`), interval, next due time and latest run. `--json` for JSON. |
| `ensemblr automation enable <NAME> --project <PROJECT>` | Show what the automation will run, then turn it on. If [what you approve](automations.md#turn-one-on) changed while you were turning it on, nothing is enabled. |
| `ensemblr automation disable <NAME> --project <PROJECT>` | Turn it off. A running command finishes, one still waiting is cancelled, and a pickup makes no further Workspace. See [Turn one on](automations.md#turn-one-on). |
| `ensemblr automation run-now <NAME> --project <PROJECT>` | Queue a run now, whatever the interval. Prints the run's id. |
| `ensemblr automation log <NAME> --project <PROJECT>` | Print the latest run's log. `--run <RUN-ID>` prints another run's. The last 50 runs of an automation are kept. |
| `ensemblr automation limit [LIMIT]` | Show or set how many pickup Sessions of one Project may be at work at once on this Machine: 1 to 10, or `default` for what each repository says. A batch counts as one. |
| `ensemblr automation machine show` | Show which Machine of the Fleet runs automations and which it is waiting for. `--json` for JSON. |
| `ensemblr automation machine set <MEMBER>` | Make this member of the Fleet the default Machine for automations. With `--project <PROJECT>`, which you can repeat, run those repositories on it and leave the default as it is. `<MEMBER>` is its name or the start of its fingerprint; `<PROJECT>` is a name, an id or a `host/path`. Asks first unless `--yes`. Turn the automations on there with `automation enable`. |
| `ensemblr automation machine follow --project <PROJECT>` | Make these repositories use the default Machine again. `--project` is required and can be repeated. Asks first unless `--yes`. |
| `ensemblr automation machine give-up <MEMBER>` | Stop waiting for a Machine that won't come back. Asks first unless `--yes`. |

A Machine that is in no Fleet runs its own automations. In a Fleet, each repository's automations run on one Machine, the default or one of its own, and `list` and `enable` say so when they will not run on the Machine you are on.

```
ensemblr automation list --project bach
ensemblr automation enable nightly --project bach
ensemblr automation log nightly --project bach
```

## The Fleet

Joining a Fleet happens in an app that reaches both Machines (see [Environments](environments.md)). The CLI manages the Fleet of this Machine's Environment afterwards, which suits a headless Machine.

| Command | What it does |
| --- | --- |
| `ensemblr fleet list` | List the members with who added each and its addresses, hostnames and port, then the removed keys. Says so when this Machine is in no Fleet. `--json` prints the Fleet's view. |
| `ensemblr fleet remove <MEMBER>` | Remove a member by name or by the start of its fingerprint. Removing this Machine is leaving the Fleet. Asks `[y/N]` first unless `-y` or `--yes`. |
| `ensemblr fleet addresses` | Show where this Environment listens and what it reports to the Fleet. `--json` prints the Fleet's view. |
| `ensemblr fleet listen <TO>...` | Set where this Environment listens: `all`, `off`, or one or more IP addresses. `--port <PORT>` sets the TCP port; without it the channel's default port stays. |
| `ensemblr fleet hostname add <HOST>` | Add a hostname other members may use to reach this Machine. |
| `ensemblr fleet hostname remove <HOST>` | Remove one. Fails if this Machine doesn't have that hostname. |

The hostname commands need this Machine to be in a Fleet.

## The daemon

These commands manage the daemon itself. `daemon stop` and `daemon logs` do not start one.

| Command | What it does |
| --- | --- |
| `ensemblr daemon start` | Start the daemon unless it runs, then say its version, process id and socket. |
| `ensemblr daemon stop` | Ask the daemon to stop and wait up to 30 seconds for its socket to go away. The next command starts it again. Says so if it was not running. |
| `ensemblr daemon logs` | Print the daemon's log file. |
| `ensemblr daemon logs --follow` | Keep printing new lines, using `tail -F`. |
| `ensemblr daemon pipe` | Joins standard input and output to the daemon's socket, starting the daemon first. The app runs it over `ssh` to reach an Environment on another Machine. You have no reason to run it by hand. |

If there is no log file yet, `daemon logs` points you to the system journal (`journalctl --user --unit ensemblr-daemon.service`), where a systemd-managed daemon logs. With `--socket`, `daemon logs` asks that daemon for its last 200 lines instead, because its log may be on another Machine; `--follow` does not work that way and is a usage error.

## See also

- [Projects and Workspaces](workspaces.md)
- [Sessions](sessions.md)
- [The Dock, terminals and scripts](terminals.md)
- [Settings, shortcuts and the command palette](settings.md)
- [Environments and the Fleet](environments.md)
- [Orchestration](orchestration.md)
