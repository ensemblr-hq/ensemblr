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

A table `[automations.<name>]` declares a command the daemon runs on an interval, with no app open. The name is 1 to 64 ASCII letters, digits and hyphens.

| Key | What it does |
| --- | --- |
| `automations.<name>.every` | How often it runs: an integer followed by `s`, `m` or `h`, at least `1m`. Required. |
| `automations.<name>.command` | The command, run through the same shell a run script uses. Required. |
| `automations.<name>.timeout` | How long a run may take before it is cancelled. Same grammar as `every`; the default is `10m`. |

```toml
[automations.factory-dispatch]
every = "15m"
command = "node .ensemblr-factory/engine/cli.mjs dispatch --json"
timeout = "10m"
```

A declared automation does nothing until the user enables it for the Project on that Environment, in Settings or with `ensemblr automation enable`. An agent can't enable one. Changing `command` turns the automation off until the user enables it again; changing `every` or `timeout` leaves it on.

Only merged settings run. The daemon reads the file from its own checkout of the Base branch at its remote tip, so an edit on a Workspace's branch changes nothing until it is merged. A run's working directory is that checkout. It gets `ENSEMBLR_CONTROL_URL`, `ENSEMBLR_CONTROL_TOKEN`, `ENSEMBLR_PROJECT_ID` and `ENSEMBLR_AUTOMATION`, plus the Project's secrets.

## Linear

| Key | What it does |
| --- | --- |
| `linear.teams` | The Linear teams this repository's work belongs to, each by its key (such as `ENG`) or its id. Without it every team's issues show. |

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
