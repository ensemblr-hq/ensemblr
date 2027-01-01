# The concierge command-line client

`concierge` is a terminal client of the Concierge daemon. It does what the app does for Tasks, Projects, Automations, Connectors, defaults and Accounts, from a shell or a script. It also runs the terminal Trigger of an Automation. This page lists every command and flag. It ends with the `concierge-server` admin commands, which manage a Sync server on its host.

## How the CLI finds the daemon

The CLI is a client only. It never starts the daemon. If nothing answers on the socket, the command fails with `the Concierge daemon isn't running: nothing answers at <socket>`. Start the daemon first (the app does this, or your service manager does).

The socket is chosen in this order:

1. `--socket PATH`, if you pass it.
2. The `CONCIERGE_SOCKET` environment variable.
3. On Linux, `$XDG_RUNTIME_DIR/concierge/daemon.sock`.
4. On macOS, `~/Library/Application Support/Concierge/daemon.sock`.

A relative path in `CONCIERGE_SOCKET` or `XDG_RUNTIME_DIR` is refused, and so is a missing `XDG_RUNTIME_DIR` on Linux when nothing else names the socket.

From a checkout of the repository, run the CLI with `just concierge …`, for example `just concierge chat "hello"`. It builds and runs `concierge-cli` and passes every argument through.

## Global options

`--socket` works after any command. So does `--account`, except on the `account` commands that take `ACCOUNT` as an argument: `unlock`, `recovery-key`, `alias`, `default`, `sign-out` and `sign-out-machine`. `--version` works on its own, as `concierge --version`.

| Flag | Meaning |
| --- | --- |
| `--socket PATH` | The daemon's socket. See the order above. |
| `--account ACCOUNT` | Where a new Task, Project, Automation or Skill lives: one of this Machine's Accounts by its email address or Sync server, or `this-machine`. Without it, the Default Account (`concierge account default`). See [Accounts and Machines](machines.md). |
| `--version`, `-V` | Print the CLI's version. Use it as `concierge --version`, without a command. |
| `--help`, `-h` | Print help for the command. `concierge help COMMAND` does the same. |

## Output, input and exit codes

- The answer goes to stdout. Everything else goes to stderr: Task ids, notices, prompts and errors. `concierge chat "…" > answer.md` keeps only the answer.
- Lists and tables print to stdout.
- A failed command prints `concierge: <message>` to stderr and exits with 1.
- If you answer no to a confirmation (Never ask, `account sign-out` or `storage clean`), nothing changes and the command exits with 0.
- `chat`, `attach`, `run` and `automation run-now --follow` follow a Task and set the exit code from how it ended:

| Code | Meaning |
| --- | --- |
| 0 | The turn finished (`chat`) or the Task went idle (`attach`, `--follow`). |
| 1 | The turn was interrupted or failed, the Task is Failed, or the Task was deleted. |
| 130 | You pressed Ctrl-C. The CLI only detaches: the Task keeps going in the daemon. |

- A malformed command line, such as an unknown flag or two flags that exclude each other, prints a usage error and exits with 2.
- Where a command takes a Task, you can give its whole id or the start of it. If the start matches more than one Task, the command asks for more of it. `concierge tasks --all` lists the ids.
- A Project is named by its name (any case), its id or the start of its id. An Automation is named by its slug (`hows-it-going` for `How's it going`), its name, its id or the start of its id.
- Every Folder path you give is made absolute from the current directory.

## Tasks

### chat

`concierge chat [OPTIONS] [MESSAGE]…` sends Claude a message and streams the answer. It starts a new Task unless `--task` names one. Without a message on the command line, it reads the message from stdin when stdin is not a terminal. An empty message is refused.

It refuses to send to a Task that is still working. Use `concierge attach` to follow it.

The CLI prints `Task <id>` to stderr when it starts a new Task. If another Machine is running a turn in the Task, it says the message waits.

| Flag | Meaning |
| --- | --- |
| `--task TASK` | Continue this Task instead of starting one. Cannot be combined with `--project`, `--folder`, `--read-only`, `--access`, `--harness`, `--grant` or `--no-grants`. The Approval mode flags are accepted but leave the Task's mode alone. |
| `--project PROJECT` | Start the new Task in this Project. |
| `--folder DIR` | Attach a Folder to the new Task. Repeat for more. |
| `--read-only DIR` | Make a Folder Read only for the new Task: one given with `--folder`, or one of its Project's. Repeat for more. Without `--project`, each one must also be given with `--folder`. |
| `--access LEVEL` | The new Task's Access level: `sandboxed`, `folder`, `home` or `full`. Without it, the default for new Tasks. |
| `--harness NAME` | The Harness the new Task runs on for its whole life: `claude-code`, `codex`, `pi` or `muse`. Without it, the default for new Tasks. |
| `--grant GRANT` | Switch a Grant on for the new Task: `browser-control` or `computer-use`. Repeat for more. The Access level must permit it: Browser control needs Folder access or higher, Computer use needs Full access. Browser control also needs Claude Code, so `--harness codex` or `--harness pi` with it is refused. |
| `--no-grants` | Start with no Grants, whatever the defaults say. Cannot be combined with `--grant`. |
| `--auto` | Approval mode Auto: act without asking, except before a permanent delete. |
| `--ask` | Approval mode Ask: ask before each write, shell command and outbound action. |
| `--never-ask` | Approval mode Never ask, permanent deletes included. Asks you to confirm first. |
| `--yes` | Confirm Never ask without being asked, as a script must. Needs `--never-ask`. |

Without `--auto`, `--ask` or `--never-ask`, the new Task gets the default Approval mode. Without `--access` or `--grant`, it gets the defaults from `concierge defaults`. See [Access levels and the sandbox](access.md) for what each level, Grant and mode allows.

Never ask needs a confirmation. On a terminal the CLI prints a warning and asks `Use Never ask? [y/N]`. Only `y` or `yes` goes ahead. Any other answer leaves things as they were. When stdin is not a terminal, the command is refused unless you pass `--yes`.

While the Task works, the CLI asks you about permission requests and Claude's Questions on the terminal:

- A permission request prints what Claude wants to do and asks `Allow? [y/n]`. When the request can be allowed for the rest of the Task, the prompt is `Allow? [y/n/t]`, and `t` allows it for the rest of the Task. A request from a Subagent starts with a line that names it, such as `Subagent on Codex: Check the totals`.
- Claude's Questions print as numbered questions. Press Enter to skip one, or type `decline` to refuse them. After the last of several, the CLI asks `Send these answers? [y = send, n = start over, decline = refuse]`.
- When the CLI has no terminal to ask on, it prints the request, says `Waiting for approval` or `Waiting for an answer`, and waits. Answer it in the app, or with `concierge attach` in a terminal.

### attach

`concierge attach [--follow] TASK` shows a Task's history, then follows it until it is idle. With `--follow` it keeps following after the Task goes idle, until you press Ctrl-C. If the Task is already idle and you pass no `--follow`, it prints the history and exits. A Failed Task prints its failure and exits with 1.

### tasks

`concierge tasks [--all]` lists Tasks, the most recently active first. `--all` includes archived Tasks.

### interrupt, archive, unarchive and delete

Each takes one `TASK`.

| Command | Effect |
| --- | --- |
| `concierge interrupt TASK` | Stop the turn the Task is working on. |
| `concierge archive TASK` | Archive the Task, stopping its agent if it runs. |
| `concierge unarchive TASK` | Bring the Task back from the archive. |
| `concierge delete TASK` | Delete the Task, stopping its agent if it runs. Its history and the files it made in its Scratch go with it. |

### outputs

`concierge outputs [--work-files] TASK` lists the files a Task created or changed that are still there. `--work-files` lists its Work files instead: the files it keeps in hidden folders such as `.work`, or in `node_modules`.

### mode, access and grant

These change a Task that exists. A higher Access level or a Grant switched on waits for a running turn to end; a lower level or a Grant switched off stops the turn at once. A new Approval mode counts at once. `access` and `grant` say on stderr that the change counts from the Task's next message. `mode` prints nothing when it succeeds. See [Access levels and the sandbox](access.md).

| Command | Effect |
| --- | --- |
| `concierge mode TASK MODE [--yes]` | Change the Approval mode. `MODE` is `ask`, `auto` or `never-ask`. Never ask asks for the same confirmation as `chat`, and `--yes` confirms it. |
| `concierge access TASK LEVEL` | Change the Access level: `sandboxed`, `folder`, `home` or `full`. The Task's agent starts again at the new level with the next message and resumes where it left off. |
| `concierge grant TASK GRANT STATE` | Switch a Grant on or off. `GRANT` is `browser-control` or `computer-use`. `STATE` is `on` or `off`. Switching `browser-control` on is refused in a Codex, Pi or Muse Code Task, which needs Claude Code for it. |
| `concierge grants` | Show whether each Grant can work on this machine. |
| `concierge computer-use stop TASK` | Stop the Task's Computer use session for the rest of its turn. The next turn asks for consent again. |

### share

`concierge share [--task TASK | --new] [--text TEXT] [FILE]…` puts files, links or text in a Composer in the Linux app. The Share picker asks which Task, unless `--task` or `--new` says. Nothing is sent until you press Send in the app.

| Flag or argument | Meaning |
| --- | --- |
| `FILE` | A file to attach or a link to share. Repeat for more. |
| `--text TEXT` | Text to share. Text piped to stdin is used only when you give neither `--text` nor a file or link. |
| `--task TASK` | Put it in this Task's Composer. |
| `--new` | Put it in a new Chat's Composer. Cannot be combined with `--task`. |

A Share holds at most 20 files, 20 links of at most 8 KiB each and 100,000 bytes of text. Text past the limit is cut off. The command hands the Share to the app that is already running, or starts `concierge-app` with it. Set `CONCIERGE_APP` to start a different program. When it succeeds, it says on stderr where the Share went and whether it had to start the app. `concierge share` is refused on macOS. There, share from an app's Share menu instead: see [the Quick panel guide](quick-panel.md#on-macos). For Linux, see [the Linux Share guide](../../linux-share.md).

The CLI also has a hidden `browser-host` command, which the browser extension starts. You do not run it yourself.

## Projects, Folders, Memory and Skills

See [Projects](projects.md) for what these are.

### projects and project

`concierge projects` lists Projects and their Folders. `concierge project …` changes them. A command that changes a Project prints the Project afterwards.

| Command | Effect |
| --- | --- |
| `concierge project create NAME [--folder DIR]… [--read-only DIR]…` | Make a Project. Each `--folder` is a Folder every Task in it gets. Each `--read-only` keeps one of those Folders Read only. |
| `concierge project rename PROJECT NAME` | Rename a Project. Its Instructions and Memory stay with it. |
| `concierge project delete PROJECT` | Delete a Project. Its Tasks leave it and stay. Its Instructions and Memory go. It is refused while any Automation is assigned to the Project, enabled or not: move or delete the Automation first. |
| `concierge project attach PROJECT FOLDER [--read-only]` | Attach a Folder to a Project, for every Task in it. Read and write unless `--read-only`. |
| `concierge project detach PROJECT FOLDER` | Detach a Folder from a Project. |
| `concierge project mode PROJECT FOLDER MODE` | Switch a Folder to `read-only` or `read-and-write` (also written `read-write`) for every Task in the Project. A Task can still make it Read only for itself. |
| `concierge project instructions PROJECT [--print]` | Open the Project's Instructions in `$VISUAL`, then `$EDITOR`, and wait for the editor to close. With neither set, the desktop's default application opens the file and the command returns at once. `--print` prints where the file is instead. |

### folder

`concierge folder …` changes the Folders of one Task, or says where a Folder is on this Machine.

| Command | Effect |
| --- | --- |
| `concierge folder attach TASK FOLDER [--read-only]` | Attach a Folder to a Task. Claude gets it from the next message. |
| `concierge folder detach TASK FOLDER` | Detach a Folder from a Task. |
| `concierge folder mode TASK FOLDER MODE` | Switch a Folder to `read-only` or `read-and-write` for one Task: one of its own, or one of its Project's. A Task cannot make a Folder its Project keeps Read only writable. |
| `concierge folder map TARGET FOLDER PATH` | Say where a Folder is on this Machine, for a Folder attached on another Machine. `TARGET` is a Project by name, or a Project's or Task's id or the start of it. `FOLDER` is the Folder as the other Machine attached it. `PATH` is its directory here. |
| `concierge folder forget TARGET FOLDER` | Forget where a Folder is on this Machine. |

### memory

`concierge memory …` works on the files of a Project's Memory, which every Task in the Project reads and adds to.

| Command | Effect |
| --- | --- |
| `concierge memory list PROJECT` | List the files, `MEMORY.md` first, each with what it is about and when it last changed, and the directory they are in. |
| `concierge memory show PROJECT FILE` | Print one file, such as `MEMORY.md` or `tone.md`. |
| `concierge memory write PROJECT FILE [--file PATH]` | Write one file, making it if it is not there. The text comes from `--file`, or from stdin when that is left out. A file is Markdown whose name ends in `.md`. The index `MEMORY.md` has one line per file, linking to it. |
| `concierge memory delete PROJECT FILE` | Delete one file and the lines of the index that link to it. |

### skill

`concierge skill …` manages Concierge Skills, which new Tasks get on every Harness next to the Harness's own.

| Command | Effect |
| --- | --- |
| `concierge skill list` | List Concierge Skills with whether new Tasks get each, then the skills each Harness keeps itself, which Concierge only reads. |
| `concierge skill show NAME` | Print the Skill's `SKILL.md`. |
| `concierge skill save [--replace NAME] [--file PATH]` | Make or change a Skill from a `SKILL.md`, read from `--file` or else stdin, and print its name. `--replace NAME` renames that Skill to the one the text names. |
| `concierge skill enable NAME` | Give new Tasks the Skill, on every Harness. |
| `concierge skill disable NAME` | Stop giving new Tasks the Skill. It stays, and `enable` brings it back. |
| `concierge skill delete NAME` | Delete the Skill, on every Machine. |

A `SKILL.md` starts with front matter between two `---` lines, then the instructions in Markdown. `name:` is lowercase letters, digits and single hyphens, up to 64 of them, with no hyphen at either end. `description:` says when to use the Skill and is required. The whole file is at most 64 KiB. A Task at Full access can make a Skill this way. Below Full access a Task cannot change one.

## Automations

See [Automations](automations.md) for Triggers, Runs and Run machines.

`concierge automation …` makes, changes, lists and runs Automations.

| Command | Effect |
| --- | --- |
| `concierge automation list` | List Automations and when they last ran. |
| `concierge automation create …` | Make an Automation. Needs `--name`, `--prompt` and one Trigger flag. |
| `concierge automation edit AUTOMATION …` | Change an Automation. Only what you name changes. |
| `concierge automation enable AUTOMATION` | Enable it, so its Trigger starts Runs again. A schedule does not catch up on the Runs it missed while disabled. |
| `concierge automation disable AUTOMATION` | Disable it. Its Trigger starts no Runs until it is enabled again. `run-now` still starts one. |
| `concierge automation delete AUTOMATION` | Delete it. Its Runs stay. |
| `concierge automation runs AUTOMATION` | List its latest 20 Runs. A deleted Automation's Runs are named by its whole id. |
| `concierge automation run-now AUTOMATION [--follow]` | Start a Run now, whatever the Trigger is. |
| `concierge automation secret AUTOMATION [--rotate]` | Show the URL and secret of the Automation's webhook. `--rotate` makes up a new secret first, and the old one stops working. |

`create` and `edit` take the flags below. `create` and `edit` print the Automation afterwards.

| Flag | Meaning |
| --- | --- |
| `--name NAME` | Its name. Required when making one. |
| `--prompt TEXT` | What each Run starts with. Required when making one. |
| `--project PROJECT` | The Project each Run's Task belongs to. |
| `--folder DIR` | Attach a Folder to each Run's Task. Repeat for more. On `edit`, the Folders named replace the Automation's own. |
| `--read-only DIR` | Make a Folder Read only for each Run's Task. Repeat for more. On `edit`, the Folders named replace its Read only Folders. |
| `--access LEVEL` | Each Run's Access level: `sandboxed`, `folder`, `home` or `full`. Folder access when making one, unless named. |
| `--auto`, `--ask`, `--never-ask` | Each Run's Approval mode. Ask is the default for a new Automation. Never ask asks you to confirm first. |
| `--yes` | Confirm Never ask without being asked. Needs `--never-ask`. |
| `--grant GRANT` | Switch a Grant on for each Run: `browser-control` or `computer-use`. Repeat for more. A Run on Codex, Pi or Muse Code starts without `browser-control`. |
| `--connector NAME` | Let each Run use only this Connector, by its name or title as `concierge connectors` shows. Repeat for more. Every other Connector is Off for the Automation. This replaces everything the Automation says about Connectors. Without it, `create` leaves its Runs following the defaults and `edit` leaves its Connectors as they are. |
| `--unseen` | Take a `--connector` name this computer has not seen, for a Connector of another Machine. Without it, such a name is refused as a typo. |
| `--machine MACHINE` | Run it on this Machine of the Account: its name, its id or the start of its id, as `concierge account` shows. Repeat for more. A new Automation runs on this Machine alone unless named. On `edit`, the Machines named replace its own. |
| `--every-machine` | Run it on every Machine of the Account, including those that sign in later. Cannot be combined with `--machine`. |

`create` needs exactly one Trigger flag. `edit` keeps the current Trigger unless you name one:

| Flag | Trigger |
| --- | --- |
| `--schedule EXPR` | On a schedule: five fields (minute, hour, day of month, month, weekday), such as `"0 9 * * MON"`. |
| `--watch DIR` | When something changes in this Folder. |
| `--webhook` | When its local webhook is called. |
| `--login` | When you log in or the machine wakes. |
| `--terminal` | When you run `concierge run AUTOMATION`. |

`edit` also takes flags that take something away:

| Flag | Effect |
| --- | --- |
| `--no-project` | Take the Automation out of its Project. Cannot be combined with `--project`. |
| `--no-folders` | Detach all of its own Folders. Cannot be combined with `--folder`. |
| `--no-grants` | Switch every Grant off. Cannot be combined with `--grant`. |
| `--all-connectors` | Drop the limit on Connectors, so its Runs follow the defaults again. Cannot be combined with `--connector`. |

### run

`concierge run [--follow] AUTOMATION` starts a Run of an Automation whose Trigger is the terminal command. It prints the Run's Task id on stdout. Any other Automation is refused: use `concierge automation run-now` for those. With `--follow`, the Task id goes to stderr and the CLI follows the Task until it is idle, with the exit codes above.

`automation run-now` behaves the same way when the Run starts on this Machine. When the Automation runs on other Machines, it says that a Run was asked for on them.

## Connectors, defaults and the network

### connectors

`concierge connectors [--project PROJECT | --automation AUTOMATION | --task TASK] [-v | --tools]` lists every MCP server Claude Code loads and each Codex app, as Connectors, with what Tasks may do with each: Allowed, Ask first or Off. Without a scope flag it shows the defaults for every Task. Name at most one scope. `-v` or `--tools` also lists each Connector's tools. See [Connectors](connectors.md).

`concierge connectors set [SCOPE] [--others] [--unseen] NAME SETTING` changes one. `SETTING` is `allowed`, `ask` (ask first on every call, even in Auto), `off`, or `default` to follow the layer below. `NAME` is the whole name (`plugin:hm:mailspring`) or its title when only one Connector has it, in any case. `--others` takes the place of `NAME` and sets every Connector the scope does not name, so the command is `concierge connectors set --others SETTING`. `--unseen` takes a name this computer has not seen. A change for a Task that only opens Connectors up waits for a running turn to end. Any other change stops its agent at once, and its next message starts it again with the change. The scope flags work before or after `set`.

### defaults

`concierge defaults` shows what new Tasks start with: the Access level, the Approval mode, the Grants, the model, the thinking level, and whether switching a Task's level or mode makes it the default too.

`concierge defaults set` changes it. Name what to change. The rest stays. Naming nothing is refused.

| Flag | Meaning |
| --- | --- |
| `--access LEVEL` | The Access level new Tasks start at: `sandboxed`, `folder`, `home` or `full`. |
| `--auto`, `--ask`, `--never-ask` | The Approval mode new Tasks start in. Never ask asks you to confirm first. |
| `--yes` | Confirm Never ask without being asked. Needs `--never-ask`. |
| `--grant GRANT` | Switch a Grant on for new Tasks, replacing the Grants they start with now. Repeat for more. A new Codex, Pi or Muse Code Task starts without `browser-control`. |
| `--no-grants` | New Tasks start with no Grants. Cannot be combined with `--grant`. |
| `--follow-last STATE` | `on` or `off`: whether switching a Task's Access level or Approval mode makes it the default for new Tasks too. |
| `--model MODEL` | The model new Tasks start on, as `claude` names it (such as `opus`), or `default` for Claude Code's own pick. |
| `--thinking LEVEL` | How long Claude thinks in new Tasks: `default`, `low`, `medium`, `high`, `xhigh` or `max`. A model that does not offer the level uses the closest one it does. |

### network

`concierge network` shows the hosts a Task's sandbox reaches below Home access. They live in `sandbox.json`, which the command edits, keeping the rest of the file. Below Home access only ports 80 and 443 leave the sandbox for these hosts. A Connector reaches its own hosts on its own port, and a port you forward for a local MCP server passes on `127.0.0.1`. A change applies the next time a Task or Run starts Claude.

| Command | Effect |
| --- | --- |
| `concierge network add HOST… [--server NAME]` | Let Folder access reach more hosts. With `--server`, let that MCP server (as `sandbox.json` names it) reach them at every level below Full access instead. |
| `concierge network remove HOST… [--server NAME]` | Stop letting Folder access, or the MCP server with `--server`, reach the hosts. |

A `HOST` is a host name (`mcp.linear.app`), a wildcard for its subdomains (`*.example.com`, which leaves out `example.com` itself) or an IP address.

## Storage, diagnostics and the daemon

| Command | Effect |
| --- | --- |
| `concierge storage [--files] [--deleted]` | Show what Concierge and its Tasks keep on disk, deleted Tasks included. `--files` lists each Task's Scratch, Outputs and session files. `--deleted` shows only deleted Tasks. |
| `concierge storage clean (--deleted-tasks \| --orphans) [--yes]` | Move deleted Tasks' Scratch and session files, or Scratch folders and Claude Code entries that belong to no Task, to the trash. Name one or both. It lists what it will move and asks first. `--yes` (or `-y`) skips the question, and is needed when stdin is not a terminal. Files Tasks made in Folders or the home directory are never part of it. |
| `concierge diagnostics` | Print what the daemon says about itself and this machine, as text for a bug report: versions, `claude`, the sandbox, Grants and where Concierge keeps things. It leaves out environment values other than `PATH`, and anything that looks like a token. |
| `concierge daemon restart [--now \| --cancel]` | Restart the daemon so an upgraded binary replaces it. It waits until no Task is working or waiting for an answer, then exits and its service manager starts it again. `--now` restarts at once, and turns in progress end as interrupted. `--cancel` withdraws a restart that is still waiting. |

## Accounts and moving things

See [Accounts and Machines](machines.md) for what these are.

`concierge account` shows this Machine's Accounts on Sync servers and the Machines signed in to each. On a terminal, it also shows a Recovery key waiting from a sign-in elsewhere.

| Command | Effect |
| --- | --- |
| `concierge account sign-in SERVER EMAIL [--recovery-key KEY] [--print-key]` | Sign this Machine in to one more Account. The server mails a code to `EMAIL`, which you type in. The code is read from stdin when it is not a terminal. A mistyped code can be tried again on a terminal, three tries in all. `SERVER` is `https://` and its host, or `http://` for a server on this computer. `--recovery-key` is for an Account that exists already. Without it, a terminal asks for the key without showing it. Elsewhere the Machine signs in locked. A key passed as an argument shows in `ps` and stays in the shell's history, so prefer the prompt or `account unlock`. `--print-key` prints a new Account's Recovery key even when the output is not a terminal. |
| `concierge account unlock ACCOUNT [--recovery-key KEY]` | Unlock an Account this Machine signed in to without its Recovery key. Without the flag, a terminal asks for the key, and otherwise it is read as one line from stdin. |
| `concierge account recovery-key ACCOUNT [--print-key]` | Make a new Recovery key and show it once. It replaces the old one. `--print-key` shows it even when the output is not a terminal. |
| `concierge account alias ACCOUNT [ALIAS]` | Give an Account an Alias. Leave `ALIAS` out to take it away. |
| `concierge account cancel` | Forget the sign-in code that is on its way. |
| `concierge account default [ACCOUNT]` | Show the Default Account, or make `ACCOUNT` it. `ACCOUNT` is an email address or Sync server, or `this-machine`. |
| `concierge account sign-out [--force] [--yes] ACCOUNT` | Sign this Machine out of an Account, which removes the Account's things from this Machine. `ACCOUNT` must be the full email address or the full host of its Sync server. `--force` forgets the Account here even when the server cannot be told. `--yes` skips the question, and is needed when stdin is not a terminal. |
| `concierge account sign-out-machine ACCOUNT MACHINE` | Sign another of an Account's Machines out. Its token stops working at once. `MACHINE` is its id, the start of its id or its exact name. |

For the other `ACCOUNT` arguments, give an Alias, an email address, a Sync server's host, or the start of one.

`concierge move KIND THING --to ACCOUNT [--from ACCOUNT]` moves a Task or Automation outside a Project, a Project with everything in it, or a Skill to another Account, or to This Machine only. `KIND` is `task`, `project`, `automation` or `skill`. `THING` is a Task's id or its start, a Project's or Automation's name or id, or a Skill's name. `--to` is an Account's email address or Sync server, or `this-machine`. `--from` says where a Skill lives now, when Skills of one name live in several Accounts. The Sync server it leaves removes the thing for good.

## The concierge-server admin commands

`concierge-server` is the Sync server. Its other commands manage it on its host. They open the server's database directly, so they work while the server runs. They are for the person who runs the server, not for people who only sign in to one. The server runs on Unix hosts.

| Flag | Meaning |
| --- | --- |
| `--config PATH` | The config file. Without it, `$CONCIERGE_SERVER_CONFIG`, then `/etc/concierge-server/config.toml`. Works with every command. |
| `--version` | Print the server's version. |

| Command | Effect |
| --- | --- |
| `concierge-server serve` | Run the server until SIGTERM or SIGINT. |
| `concierge-server accounts list` | List every Account. |
| `concierge-server accounts remove ADDRESS` | Delete an Account with its Machines, events, blobs and Published copies, and remove the Tasks it started from the Accounts that share them. |
| `concierge-server machines list [--account ADDRESS]` | List the signed-in Machines, or only those of one Account. |
| `concierge-server machines remove MACHINE_ID` | Sign a Machine out. The last Machine of an Account takes the Account and everything it started with it. |
| `concierge-server published list` | List every Published copy by id, Account and when it was published. |
| `concierge-server unpublish ID` | Remove a Published copy and the files nothing else names. |

The server reads its SMTP password from `CONCIERGE_SERVER_SMTP_PASSWORD`, which wins over the config's `password_file`. It logs to stderr. `CONCIERGE_SERVER_LOG` picks what is logged, in `tracing`'s target syntax: `info` (the default), `debug`, or `info,ensemblr_server=debug`. A failed command prints `concierge-server: <message>` to stderr and exits with 1. The config file's keys are documented in `crates/ensemblr-server/config.example.toml`.

## See also

- [Tasks](tasks.md)
- [Projects](projects.md)
- [Access levels and the sandbox](access.md)
- [Connectors](connectors.md)
- [Automations](automations.md)
- [Accounts and Machines](machines.md)
- [The Concierge guide](README.md)
