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

A run script example:

```toml
[scripts]
setup = "bun install"

[scripts.run.dev-server]
command = "bun run dev"
icon = "globe"
default = true

[scripts.run.storybook]
command = "bun run storybook"
```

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

## Secrets from Infisical

`[infisical]` points the repository at an Infisical project; no credential is ever written here.

| Key | What it does |
| --- | --- |
| `infisical.project_id` | The project's id. Without it the block is ignored. |
| `infisical.environment` | The environment to read, such as `dev`. Without it the block is ignored. |
| `infisical.path` | The secret path in the environment, `/` by default. |
| `infisical.recursive` | Also read the folders under `infisical.path`. |
| `infisical.site_url` | The instance's URL, for a self-hosted or EU deployment. |
| `infisical.project_name` | The project's name, for display. |

## Linear

| Key | What it does |
| --- | --- |
| `linear.teams` | The Linear teams this repository's work belongs to, each by its key (such as `ENG`) or its id. Without it every team's issues show. |

## Prompts

Instructions the team shares for Ensemblr's action buttons. A user's own text in Ensemblr's settings wins over these for that user.

| Key | What it does |
| --- | --- |
| `prompts.general` | Put before the first message of every new chat tab in the repository. |
| `prompts.code_review` | Steers the Review button. |
| `prompts.create_pr` | Steers the Create PR button. |
| `prompts.fix_errors` | Steers the Fix errors button. |
| `prompts.resolve_conflicts` | Steers the Resolve conflicts button. |
| `prompts.branch_rename` | Steers how branch names are generated. |
