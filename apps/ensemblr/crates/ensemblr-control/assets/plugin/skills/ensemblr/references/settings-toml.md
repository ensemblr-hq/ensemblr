# `.ensemblr/settings.toml`

The repository's committed Ensemblr settings, read from its root. Every Workspace of the Project reads the file on its own branch, so a change reaches a Workspace once it is on that Workspace's branch. Nothing secret goes here: the file is committed. Keys are snake_case; an unknown key is reported and ignored.

## Scripts

| Key | What it does |
| --- | --- |
| `scripts.setup` | Command run in each new Workspace, such as installing dependencies. It is skipped while what it depends on is unchanged. |
| `scripts.archive` | Command run before a Workspace is archived. |
| `scripts.run` | Either one command (an implicit script named `run`, the default), or a table of named scripts, `[scripts.run.<name>]`. |
| `scripts.run.<name>.command` | The named script's command. An entry without one is dropped. |
| `scripts.run.<name>.default` | `true` marks the script the Run button starts. The first one marked wins; with none marked, the first declared script is the default. |
| `scripts.run.<name>.icon` | One of a fixed list of icon names (`play`, `server`, `globe`, `test-tube`, `hammer` and more); anything else shows `play`. |
| `scripts.run.<name>.available_in` | Where the script is offered. Ensemblr runs locally, so a script that lists places without `local` isn't offered. |
| `scripts.run_mode` | `concurrent` (the default) lets a run script run in several Workspaces at once; `nonconcurrent` runs one at a time across the Project. |
| `scripts.auto_run_after_setup` | `true` starts the default run script once the setup script exits 0. |

A run script example. Each dev server binds a port from the Workspace's block (see Reserved variables below), with the framework's own default as the fallback, so the same command works outside Ensemblr:

```toml
[scripts]
setup = "bun install"

[scripts.run.dev-server]
command = "bun run dev --port ${ENSEMBLR_PORT:-3000}"
icon = "globe"
default = true

[scripts.run.storybook]
command = "bun run storybook -p $((${ENSEMBLR_PORT:-6005} + 1))"
```

Scripts run in a POSIX shell (`/bin/sh`), so `${VAR:-default}` and `$((…))` expand. A Dock shell runs the user's login shell instead, which may not be POSIX (fish, nushell). Pass the port the way the tool takes it: a `--port` flag, a `PORT=` prefix, or a config file that reads the variable. A framework that ignores `PORT` and has no flag needs its config file to read `ENSEMBLR_PORT`.

An agent starts a run script with `ensemblr_start_terminal` (`kind: "run"`, `scriptName: "dev-server"`), after `ensemblr_list_run_scripts` named the choices. A name that isn't configured is `not-found`, and only one run script runs in a Workspace at a time.

## Git

Each key overrides the user's own Git setting for this repository.

| Key | What it does |
| --- | --- |
| `git.branch_from` | The branch new Workspaces are cut from. |
| `git.branch_prefix` | The prefix of new Workspaces' branch names. |
| `git.remote_origin` | The remote Ensemblr treats as origin. |
| `git.delete_local_branch_on_archive` | Delete the local branch when a Workspace is archived; the remote branch stays. |
| `git.archive_after_merge` | Archive a Workspace once its pull request merges. |
| `git.update_base_after_merge` | Fast-forward the local base branch once a pull request merges; a base with local commits of its own is left alone. |
| `git.set_upstream_on_push` | Make a plain `git push` set the branch's upstream in new Workspaces. |
| `git.show_upstream_issues` | List GitHub issues from a fork's upstream instead of from origin. |

## Environment and files

| Key | What it does |
| --- | --- |
| `environment_variables` | A table of variables every Session, script and terminal of the Project gets. Names are POSIX identifiers; values are strings. Never a secret. |
| `file_include_globs` | Gitignore-style patterns of untracked files (such as `.env*`) copied into each new Workspace. A `.worktreeinclude` file at the repository's root wins over it. |

### Reserved variables

Ensemblr sets these in every Session, terminal and script of a Workspace, over anything a layer above sets:

| Variable | Value |
| --- | --- |
| `ENSEMBLR_PORT` | The first of ten ports reserved for the Workspace, stable while it exists. `ENSEMBLR_PORT + 1` to `+ 9` are the Workspace's too, so a second and third dev server take `+ 1` and `+ 2`. A Workspace created before Ensemblr reserved ten ports keeps its old port, and no newer Workspace's ports overlap the ten from it. When the range has no free block left, a new Workspace gets a single port, and then only `ENSEMBLR_PORT` itself is sure to be its own. |
| `ENSEMBLR_WORKSPACE_NAME` | The Workspace's name. |
| `ENSEMBLR_WORKSPACE_PATH` | Its worktree; a Child worktree's folder in a child. |
| `ENSEMBLR_ROOT_WORKTREE` | The root worktree, in a Child worktree. |
| `ENSEMBLR_ROOT_PATH` | Ensemblr's root folder. |
| `ENSEMBLR_DEFAULT_BRANCH` | The Workspace's base branch, when one is known. |

Never hard-code a dev server's port in a run script, a setup script or a config file the repository commits: two Workspaces running the same script would fight over it.

## Secrets from Infisical

`[infisical]` points the repository at an Infisical project; no credential is ever written here.

How the values reach a process:

- Ensemblr resolves them when a terminal or a setup, run or archive script starts in the Workspace, or a compute-queue job is queued, and puts them in that process's environment. A Session's own shell never gets them: run what needs a secret as a run script, through `ensemblr_run_queued`, or in a Dock shell (`ensemblr_start_terminal`, `kind: "spawn"`).
- Precedence, later wins: Infisical, then `environment_variables` and the user's plain variables, then the user's Secret rows (app, repository, Workspace), then the reserved `ENSEMBLR_` variables. Values of four bytes or more are redacted from terminal output Ensemblr reads.
- Don't wrap commands in `infisical run --`, write a secret's value into `.env` or any file, or add a secret to `environment_variables`. A secret Infisical doesn't hold goes in a Secret row, which only the user sets, in Settings.

Which link a Workspace uses, and who sets it:

- The user links a project in Settings, in the repository's Secrets pane. That writes this block, and Ensemblr records the project as one the user approved.
- An `[infisical]` block on a Workspace's branch counts only when it names the project the Project's main checkout already links, or one the user approved. A block an agent adds for a new project is ignored, with a warning, until the user links it in the Secrets pane. Tell the user that step when you add one.
- A `.infisical.json` in the main checkout is a detected link: Ensemblr resolves it until the user dismisses it, and the user can save it into this block. Ensemblr never writes `.infisical.json`.
- Ensemblr reads the project with a Machine Identity the user added in Settings, Integrations: the one whose instance matches `infisical.site_url`, or the one the user chose for the repository. With neither, nothing resolves and the Workspace shows a notice.

| Key | What it does |
| --- | --- |
| `infisical.project_id` | The project's id. Without it the block is ignored. |
| `infisical.environment` | The environment to read, such as `dev`. Without it the block is ignored. |
| `infisical.path` | The secret path in the environment, `/` by default. |
| `infisical.recursive` | Also read the folders under `infisical.path`. |
| `infisical.site_url` | The instance's URL, for a self-hosted or EU deployment. |
| `infisical.project_name` | The project's name, for display. |

## Automations

A table `[automations.<name>]` declares what the daemon does on an interval, with no app open. The name is 1 to 64 ASCII letters, digits and hyphens. A block either runs a command or picks up issues. One that mixes the two, or has neither, is reported and skipped.

A declared automation does nothing until the user enables it for the Project on that Environment, under Settings → Repository → Automations or with `ensemblr automation enable`. An agent can't enable one. Changing `command`, `issues` or `prompt` turns it off until the user enables it again; changing any other key leaves it on. A pickup is also approved for the repository its forge issues come from: when that becomes another one (a remote, `gh repo set-default`, `git.forge`, `git.remote_origin` or `git.show_upstream_issues` changed), the next run starts nothing and turns it off until the user enables it again.

Only merged settings run. The daemon reads the file from its own checkout of the Base branch at its remote tip, so an edit on a Workspace's branch, to a block or to a scope, changes nothing until it is merged. One automation of a Project runs at a time.

### Run a command

| Key | What it does |
| --- | --- |
| `automations.<name>.every` | How often it runs: an integer followed by `s`, `m` or `h`, at least `1m`. Required. |
| `automations.<name>.command` | The command, run through the same shell a run script uses. Required. |
| `automations.<name>.timeout` | How long a run may take before it is cancelled. Same grammar as `every`; the default is `10m`. |

```toml
[automations.nightly-report]
every = "24h"
command = "node scripts/report.mjs"
timeout = "10m"
```

A run's working directory is the daemon's checkout. It gets `ENSEMBLR_CONTROL_URL`, `ENSEMBLR_CONTROL_TOKEN`, `ENSEMBLR_PROJECT_ID` and `ENSEMBLR_AUTOMATION`, plus the Project's secrets.

### Pick up issues

Each ready issue gets a Workspace made from it and a root Orchestrator with AFK on. Its first message is the prompt, a space and the issue as an `<attached_link>`. When the prompt is a slash command, the command gets the issue's URL as its argument and the `<attached_link>` follows it. With `batch = true` one Workspace and one Orchestrator take all of them.

| Key | What it does |
| --- | --- |
| `automations.<name>.every` | How often it looks for ready issues. Same grammar as above. Required. |
| `automations.<name>.issues` | The ready marker: the name of a workflow status on Linear and Kaneo, or of a label on GitHub and GitLab. Case doesn't matter. Required. |
| `automations.<name>.prompt` | What the Session is told. Required. It can't be a `/goal` command, which only the user may send. |
| `automations.<name>.max_active` | How many Sessions started by the Project's pickups may be at work at once, 1 to 10. The default is 2. Another value drops the block. |
| `automations.<name>.batch` | `true` starts one Session for all free ready issues. The default is `false`: one Session for each. A value that is no boolean drops the block. |

```toml
[automations.implement]
every = "15m"
issues = "Ready for agent"
prompt = "/factory:maintain implement"
max_active = 2

[linear]
teams = ["WEB"]
projects = ["Website"]
```

- **Scope.** GitHub and GitLab issues come from the Project's own repository. With `git.show_upstream_issues` they come, on GitHub, from the repository the `upstream` remote names, else from the one `gh repo set-default` chose, else from its own; on GitLab, from the project it was forked from, when there is one. Settings and `ensemblr automation enable` name that repository. When the repository or its forge can't be named, the run fails and enabling is refused; `git.forge = "none"` stops the asking. Linear issues need `linear.teams` or `linear.projects`, and Kaneo issues need `kaneo.projects`; what the user picked in Settings, Repository, Issues counts instead of them, and an empty pick takes no issue. A connected tracker without its scope is skipped, and the run says so. So are Linear issues when `linear.teams` or `linear.projects` can't be read. A key or name that two organizations use is skipped too: name the team or project by its id. A team or project that no connected account knows is named by the run, as is a ready marker that no tracker it asked has as a status or a label.
- **A batch.** One run with `batch = true` opens one Workspace from the base branch, named after the automation and its own folder (`explore-gliere`), and one Session for at most 20 issues. The first message is the prompt and each issue, separated by spaces. The Session takes one place of the limit. While it is at work the block starts nothing, so new issues wait and are taken together. The Workspace is linked to none of the issues: `ensemblr_get_linked_issue` names none, a merge completes none, and the Backlog still shows them. It holds them for its own block until it is archived.
- **Order.** Highest priority first, then the oldest update. Kaneo reports no update time, so its issues go by creation time. A run reads at most 1,000 ready issues of each tracker and says when there were more.
- **What it starts from.** The remote and base branch come from the merged file, under your own settings. The Session starts on your default model, except that a frontier default is swapped for the standard model of the same Harness. When that Harness has only frontier models, the run fails.
- **What it leaves out.** An issue that a live Workspace on this Environment came from, whoever made that Workspace. A Workspace that a pickup of the same Project with another `issues` marker made stops counting once its Session is idle and not set to continue at a reset, so one block can hand an issue on to the next by moving it to that block's marker. Renaming a block starts nothing again. Moving a Workspace to another Machine archives the copy here, so its ready issue can be picked up again. An assignee or a Backlog dismissal doesn't matter.
- **Hand-over.** When a pickup's Session stops working without failing, the Project's pickups with another `issues` marker run at once.
- **Archive.** After a pickup's Session stops without failing, its own block checks once at the next tick, starting nothing and keeping its interval. Its Workspace is archived at the following tick once that check reads everything and finds none of its issues marked, so a triage Session that moves or closes every issue lets its Workspace go. It stays when another block had already made a Workspace for one of the issues, when something in it still runs or waits, when it holds changes, commits or a pull request, when the turn of the pickup's Session failed, was stopped or ended without an answer, when a message started another turn in one of its Sessions (one steered into a running turn and then answered doesn't count), or when the user pinned it, has it open, added a chat or restored it. The daemon log says once what kept a Workspace whose issues are no longer marked. A Session that leaves uncommitted files keeps its Workspace.
- **No retry.** A failed Session frees its place, and its Workspace still blocks the issue. A Session that hit a usage limit with Continue at reset armed keeps its place until it resumes. The user retries by archiving that Workspace while the issue is ready.
- **The tracker.** Pickup changes no issue. The prompt has to tell the Session to move the issue off the ready marker; `ensemblr_get_linked_issue` names the issue and the account to use.
- **The limit.** The user can set one limit for an Environment, 1 to 10, under Settings → You → Automations (**Issues at once**) or with `ensemblr automation limit`. It replaces `max_active` there, for each Project by itself, and is never written to this file.
- **A slash command.** A prompt that starts with `/` runs as a command, ahead of `prompts.general`, the attachment and Ensemblr's own context, which follow as its arguments. In Pi, a prompt template passes on only the arguments it names, and an extension command passes on nothing.

### Which Machine runs them

In a Fleet, pickups and commands of one repository run together on its Automations Machine: the default chosen by the user, or a choice for that repository. The user selects the default under Settings → You → Automations (**Default Machine**) and a repository choice under Settings → Repository → Automations, or with `ensemblr automation machine set <member> --project <project>`. Without `--project`, `set` changes the default and its followers, leaving exceptions where they are. `machine follow --project <project>` uses the default again. A canonical `host/path` can name a repository not cloned here. A repository without a git remote follows the default. An unreadable clone holds instead of falling back. Agents cannot select a Machine. Repositories whose pickup sources overlap must run on one Machine; a split choice is refused with the repository and shared source. With none selected, or while that Machine is off, nothing runs. After a change, the new Machine waits until the old one's work has ended. After a start or a wake, the selected Machine asks the others first. While it can reach none of them it keeps trying for 30 seconds, then runs anyway. A Machine outside a Fleet, or reached only over SSH, runs what is turned on there.

The limits of that rule:

- A Machine you gave up on runs until it hears of it. A Machine you removed runs until it hears of it or a member turns it away. Either way it then starts nothing more, and what is already running finishes.
- A selected Machine that a member of its list won't let in starts nothing, and Settings names that member. It starts again when the member lets it in, or when you remove that member from the Fleet.
- Machines that haven't met run by themselves, and finish what was running when they meet. Two choices made on Machines that can't reach each other can both run until they meet.
- After a move, an issue that is ready again, or a Session you resume on the old Machine, can lead to a second start.
- A Machine restored from an old backup can believe it is still chosen until it reaches the Fleet.

Repository choices use normalized origins. Old work stays charged to the origin under which it started. Source growth and takeover ask the Fleet again; the shared-issue guarantee requires a completed whole-list exchange between contenders. An issue moved between tracker projects can be picked twice. Rolling back to a release without repository choices loses them locally and may run beside a pinned Machine. Project-wide charges can conservatively hold an old origin until all of that Project’s work drains (ADR 0316).

## Linear and Kaneo

| Key | What it does |
| --- | --- |
| `linear.teams` | The Linear teams this repository's work belongs to, each by its key (such as `ENG`) or its id. Without it, and without `linear.projects`, every team's issues show, and no Linear issue is picked up. |
| `linear.projects` | The Linear projects this repository's work belongs to, each by its name or its id. With `linear.teams` too, only those teams' issues in these projects belong to it, everywhere. |
| `kaneo.projects` | The Kaneo projects this repository's work belongs to, each by its key or its id. Without it every reachable project's issues show, and no Kaneo issue is picked up. |

These are the team's default. Once the user picks a repository's teams and projects in Settings, Repository, Issues, that list is used instead, for the Board, New Workspace and picking up issues.

## Prompts

Instructions the team shares for Ensemblr's action buttons. A user's own text in Ensemblr's settings wins over these for that user.

| Key | What it does |
| --- | --- |
| `prompts.general` | Put before the first message of every new chat tab in the repository. A first message that is a slash command goes ahead of it. |
| `prompts.code_review` | Steers the Review button. |
| `prompts.create_pr` | Steers the Create PR button. |
| `prompts.fix_errors` | Steers the Fix errors button. |
| `prompts.resolve_conflicts` | Steers the Resolve conflicts button. |
| `prompts.branch_rename` | Steers how branch names are generated. |
