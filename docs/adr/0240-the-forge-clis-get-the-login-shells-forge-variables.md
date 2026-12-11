# The forge CLIs get the login shell's forge variables

The daemon starts git and `gh` through `spawn::command`. They get the daemon's own environment, the daemon's `PATH` and, since `adopt_login_agent`, the login shell's SSH agent. A daemon that launchd or the desktop session started doesn't have the variables the user exports in a shell profile. A user who signs `glab` in with `GITLAB_TOKEN` in their shell, as this repository's user does for gitlab.com, sees `glab` work in every terminal and fail with HTTP 401 when the daemon runs it. `GH_TOKEN` has the same gap today; it goes unnoticed because most users sign `gh` in to the keyring.

## Decision

**The daemon adopts the login shell's forge variables.** At start it reads the login shell's environment once, the same `-l -i` read `adopt_login_agent` makes (one read serves both), and keeps these variables when the shell sets them:

- GitHub: `GH_TOKEN`, `GITHUB_TOKEN`, `GH_ENTERPRISE_TOKEN`, `GITHUB_ENTERPRISE_TOKEN`, `GH_HOST`, `GH_CONFIG_DIR`.
- GitLab: `GITLAB_TOKEN`, `GITLAB_ACCESS_TOKEN`, `OAUTH_TOKEN`, `GITLAB_HOST`, `GITLAB_URI`, `GL_HOST`, `GITLAB_API_HOST`, `GITLAB_API_PROTOCOL`, `GLAB_CONFIG_DIR`.

Every child `spawn::command` starts gets them: git (whose credential helpers may be `gh` or `glab`), `gh`, `glab` and the other tools the daemon runs itself. A Workspace's archive script and a queued compute job get none (ADR 0244): they run repository code, `spawn::base_command` starts them, and a token in their environment could be printed to a log. A value the login shell sets wins over the one the daemon inherited, so the daemon sees what the user's terminals see. A variable the shell doesn't set leaves the inherited value alone.

**The daemon reads them again when asked.** Setup's Check again, and a sign-in that just finished, read the login shell again, at most once every 10 seconds. A token exported after the daemon started then works without a restart.

**The values stay in memory.** They are held as secret values: never logged, never written to the store or a cache, and never sent to the app. The diagnostics bundle lists each name with "set" or "not set". The one exception is the Copy sign-in the user starts (ADR 0191, ADR 0242), which sends a token to another of the user's Environments over the encrypted connection, as `gh`'s copy does today.

**A token in the environment counts as signed in.** Setup's sign-in check passes when the CLI accepts the token, and its row says where the token came from, for example "Signed in as psoldunov (from `GITLAB_TOKEN`)". The user then knows that signing out in `glab` won't change what Ensemblr uses.

## Considered options

- **Passing the whole login environment to every child.** A login shell's variables change how git, Nix and build scripts behave, and the daemon's children would stop matching what the tests pin. A named list is easy to reason about and to extend.
- **Asking the user to set the variables for launchd (`launchctl setenv`) or the systemd user session.** That has to be redone after each boot, and the app can't check it.
- **A token field in Settings.** Ensemblr would store a forge token, against ADR 0125 and ADR 0199.

## Consequences

- `GH_TOKEN` in a shell profile now reaches the daemon's `gh` too. A user with both a keyring sign-in and `GH_TOKEN` sees the token's account, the same as in their terminal.
- Terminals, run scripts and agent Sessions keep their own environments (ADR 0114, ADR 0217); this ADR changes only what `spawn::command` gives its children, and not even that for an archive script or a queued job.
- A login shell that takes too long or fails gives no variables, and the daemon keeps its inherited ones, as with the SSH agent.
