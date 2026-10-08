# Every `claude` process runs with the user's login-shell environment

The daemon is started by a systemd user unit or a launchd agent, and the environment it gets there is close to empty. The user's real setup lives in their shell startup files: `~/.zshrc`, `~/.bashrc`, `config.fish`. The daemon used to ask the login shell for its `PATH` and run `claude` with that, leaving every other variable as the daemon had it. That breaks anyone who keeps more than a `PATH` in those files: an `ANTHROPIC_API_KEY`, `CLAUDE_CODE_USE_BEDROCK` or `CLAUDE_CODE_USE_VERTEX` with their AWS or Google credentials, proxy settings such as `HTTPS_PROXY` and `NO_PROXY`, tokens that MCP servers read from the environment. A user whose API key is exported only in `.zshrc` gets "not logged in" from `claude auth status`, and the app tells them to run `claude /login`.

The daemon now captures the login shell's whole environment once, at start, and gives it to every `claude` process on top of the daemon's own environment. It runs `$SHELL -l -i -c` with a script that prints a random start marker, runs `env -0`, and prints a matching end marker, then reads what lies between them. The two markers differ because dash sets `_` to the last argument of the previous command, so the dump itself contains the start marker. The script uses only `echo`, `;` and an external `env`, so it runs the same in sh, bash, zsh and fish. `PWD`, `OLDPWD`, `SHLVL` and `_` describe the shell rather than the user's setup, and are dropped. Concierge's own variables are a small fixed set, applied after the captured ones, so they win when a name is in both. VS Code does the same for the processes it starts.

The captured environment is an opaque overlay. The daemon never inspects it, logs it, stores it or sends it over the socket, and `Cli`'s `Debug` output prints variable names only. ADR 0001 still holds: the daemon doesn't read, store or proxy Claude credentials. It starts `claude` in the environment the user's terminal would give it.

## Considered options

- **Keep the `PATH` only, and document `environment.d` on Linux and `launchctl setenv` on macOS.** This captures less, but API-key, cloud-provider and proxy users would have to learn service-manager plumbing before Concierge works, and until then they would see a wrong "run `claude /login`". Anyone who runs Claude Code from VS Code already expects their shell environment to carry over.

## Consequences

- A changed shell startup file takes effect after a daemon restart.
- The capture costs one interactive login-shell start at daemon start. The `PATH` lookup already paid for it.
- Phase 6's sandbox decides which of these variables a sandboxed Task's process may see. Until then Tasks run at Full access and get all of them.
- `env -0` must exist on the target. GNU coreutils and busybox have it; phase 13 checks the macOS `env`. If the shell runs but prints no environment, as it would without `-0`, the daemon asks it once more for its `PATH` alone. If the shell is missing or times out, the daemon doesn't ask a second time and searches the usual install directories, as before.
