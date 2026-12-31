# Muse Code is the fourth Harness, in both apps

Amends [ADR 0087](0087-a-task-runs-on-claude-code-or-codex-and-codex-runs-through-its-app-server.md), [ADR 0089](0089-a-task-can-run-on-pi-and-other-providers-come-through-it.md), [ADR 0110](0110-claude-code-codex-and-pi-are-equal-harnesses-in-ensemblr.md), [ADR 0121](0121-one-daemon-gate-judges-every-agent-tool-call.md), [ADR 0235](0235-agents-start-other-agents-only-as-ensemblr-sessions.md) and [ADR 0299](0299-the-task-decides-about-a-tool-call-before-the-harness-runs-it.md).

ADR 0089 made Pi the third Harness and said Concierge adds no other, since every further provider comes through Pi. ADR 0110 named three equal Harnesses and said a fourth has to bring the whole list before it ships. Muse Code, Meta's `muse` CLI, brings that list. Its subscription works only inside Muse Code: Meta's terms don't allow it in another harness, so Pi can reach Meta's models with an API key and not with the plan. That makes Muse a program of its own to drive, not one more provider.

`muse serve` speaks a documented JSON-RPC protocol over stdio, MSP, with sessions, branches, steering, Questions, goals, background work, Subagents, MCP status and usage windows. What it lacks is a gate that fails closed. Its hooks run a call when they crash, time out or are killed, and a repository's own hook can rewrite a call after ours allowed it.

## Decision

**Muse Code is the fourth Harness.** Its word is `muse`, it is named Muse Code, its agent is Muse, and both apps draw it with Meta's symbol from Lobe Icons in the text colour. `ensemblr-muse` drives it and nothing else reads MSP. The rule of ADR 0089 holds otherwise: a provider gets no Harness of its own. A program gets one when it brings ADR 0110's list and something no other Harness can reach.

**The daemon drives `muse serve`, the user's own install and login.** It never reads, stores or proxies the login, and never writes to the user's `~/.config/muse`. The driver has its own types for the messages it uses. It refuses a Muse older than 1.5.5, the version the gate was proven on, and the apps call such an install "Too old". A newer one runs, with the quiet mark of ADR 0228.

**Two hooks make the gate.** The first is the shell relay Codex uses (ADR 0169), given on the command line. It holds each call and hands it to the daemon as a permission request, so `ensemblr_policy::gate` and the Permission mode decide in Ensemblr, and the Approval mode, Access level and Connectors in Concierge. The second hook answers over MSP, from the daemon's own process, after every other hook has run. It lets a call go on only when the first hook allowed exactly that tool with that input, once. A killed shell, a crash or a hook that rewrites the call ends in a refusal. Muse's own approvals and its approval judge are off. The driver gates every process it starts, whatever its caller asks. A shell call that asks for `sandbox_permissions` or `unix_socket_paths` is refused.

**A repository's Muse hooks don't run.** When a worktree has `.muse/hooks.json`, a first process without trust lists its hooks and runs none. The real process then starts with each of them switched off by its key. This happens again at every start and resume.

**A Session that can't promise this doesn't start.** Muse's `hook/list` names neither of our two hooks, so before the first message the driver proves them on a throwaway session, with `session/userShell` and two harmless commands of the form `: # <nonce>`. On the first the relay allows and the wire hook denies; on the second the relay denies. Both refusals have to come back with the right Session, turn, tool and input. The driver also checks that no repository hook is left on and that no plugin has a hook, since a plugin's can't be switched off. Any missing or odd answer fails the start, and the app says why. These checks stop the Session. They can't undo what a plugin's hook did while the process started.

**Every process gets a private data folder.** `XDG_DATA_HOME` points into the app's own data, so the user's Muse plugins, whose hooks would run beside ours, stay out. The login stays where it is, in the Keychain or `~/.config/muse`. Ensemblr keeps one folder for all Sessions. Concierge keeps one per Task at every Access level, so no Task reads another's. The variable also reaches the commands the agent runs, where it would move other tools' data, so the wire hook rewrites a `bash` or `monitor` command with a prefix that gives the user's own value back, or unsets it. The transcript keeps the original command.

**Who may set which of Muse's variables.** The process starts with the login shell's environment, as `muse` in a terminal and the app's sign-in do, over the daemon's own. A variable the user set there reaches Muse, except the ones that let a call pass a hook (`MUSE_EXPERIMENTAL_REMINDER_SUBAGENT_HOOKS_OFF`, `MUSE_PERMISSION_PROFILE_FAIL_OPEN`), which are removed. The settings layers arrive merged, a repository's committed file among them, so nothing in them can set a variable whose name starts with `MUSE_` or `TBH_`. Their one say is an opt-out from Contributor mode. An opt-out wins wherever the user wrote it: the login shell, the daemon's environment or a layer. If a layer moves `HOME` or `XDG_CONFIG_HOME`, the user's own Muse setting can't be read, so Contributor mode is off. Only our sandbox writes the wrapper's variables, and they pass as they are. The driver's own come last. `ENSEMBLR_CONTROL_TOKEN` is taken out, because Muse hands its whole environment to the agent's commands; the driver puts the token in our MCP server's header instead.

**Muse names its sessions.** The daemon records the id as it does for Codex. A Move or Sync takes `session.jsonl` and each Subagent's, and Muse rebuilds the rest.

**A goal is set, never edited.** `goal/edit` leaves paused work paused, so the driver sends `goal/set`, which replaces the goal and wakes it. Muse takes no token budget, so the goal editor hides the field. After a resume the driver looks for an earlier goal in the background, at most eight pages of 1,000 events back.

**Concierge's sandbox holds Muse, and Muse's own stays off.** Seatbelt can't start inside Seatbelt. Below Full access a Muse Task writes its own data folder and Muse's configuration folder except `settings.json`, `hooks.json` and `trust.json`, so a refreshed sign-in is kept, and reaches `api.meta.ai` and `auth.meta.com`. It reads only the user's skills from their own Muse data, where `TBH_USER_SKILLS_HOME` points every process. A Task on another Harness sees nothing of Muse's login or data. The sandbox hides the user's Claude Code and Codex folders, and Muse refuses to start when it can't look there for rules, so there the driver tells it not to look (`MUSE_EXPERIMENTAL_FOREIGN_PERSONAL_CONTEXT_KILL`, undocumented). A Project's or Folder's `.muse` is protected as `.codex` and `.pi` are.

**The apps say what Contributor mode does.** On a Muse subscription Meta may train its models on the user's prompts, code and answers, in exchange for more usage. Both apps say so where Muse is set up and in Settings, and let the user turn it off for our Sessions. The setting follows Muse's own until then. The apps never turn it on.

**Agents don't start Muse from a shell.** `muse exec`, `muse serve`, `muse acp` and `muse attach`, its bridge to a live session, join the refused forms of ADR 0235.

## Considered options

- **`muse acp`.** It has no branches, goals, steering, thinking levels or MCP status, and loads our tools only after a change to the user's trust file.
- **Meta's MIT SDK crate.** It fixes one exact Muse version while the installed one updates itself weekly, starts the process itself where Concierge has to wrap it, and can drop notifications for a slow reader.
- **The MSP hook alone.** It has to answer within 10 seconds, so it can't wait for the user, and a missing or malformed answer lets the call run.
- **The MSP hook answering `ask`.** Muse then waits for an approval with no limit and no shell is involved. A refusal ends the whole turn, so the model never learns why.
- **The relay alone.** Killing the shell Muse starts lets that one call run.
- **An untrusted workspace.** It drops the repository's hooks and its `.mcp.json` too, and with them `AGENTS.md`, project skills and every stdio MCP server.
- **Hiding `.muse/hooks.json` from the process.** That needs a mount namespace, which macOS doesn't have.
- **Reaching Muse's models through Pi only.** It works with an API key and already does. It leaves out the plan people buy.

## Consequences

- **An older release can't read a Muse Session.** It skips the event that opened one: the Session is missing from its Workspace, and a Concierge Task is missing or keeps its earlier Harness. Nothing is deleted, and the next update shows them again. A memory a Muse Session saved is skipped the same way.
- **`EVENT_FORMAT` stays 4 in Ensemblr and 1 in Concierge.** ADR 0230, 0233 and 0255 raised it for words an older daemon can't read. The number does one thing: it takes the release's automatic rollback away (ADR 0220). That rollback only happens when a new daemon never came up, and until it is up nobody can open a Muse Session. Raising it would cost every user the safety net and protect nothing. The exception is ADR 0220's own: a second user or instance of the same install that already runs the new version. A person who installs an older version by hand loses sight of their Muse Sessions until they update.
- The protocol versions are 106 and 58. Computers of a Fleet on different releases refuse each other, as after every change. A Machine of a Concierge Account on an older release doesn't show Muse Tasks.
- **Three undocumented Muse switches carry the gate**, and Muse releases weekly and updates itself. If a release drops one, no Muse Session starts until the app is updated. We chose that over a call nobody checked.
- The start-up proof runs a command of the driver's own. It shows that this process asks both hooks and honors a denial from each. It can't show the same for every model tool call; the version check stands for that.
- If the daemon dies, or takes more than 10 seconds to answer, while a call waits that nobody approved, Muse can run it.
- A trusted workspace starts the stdio servers in the repository's `.mcp.json` before any gate, as it does for Claude Code. Their tools' calls are gated.
- The user's own Muse hooks and plugins don't run in our Sessions, and `muse resume` doesn't list these Sessions.
- Muse sends the user's Claude Code and Codex rules and skills to its model, as it does in a terminal. A Concierge Task below Full access is the exception.
- A child's work reaches a Concierge Task up to two seconds late, because Muse reports none of it by itself and the driver reads it while a Subagent runs. Ensemblr turns native Subagents off, as for Codex.
- A used-up plan that Muse reports only as text is recognised by its words. If Meta rewords it, the turn reads as a plain failure with Muse's own text.
- A goal older than the eight pages the driver reads back is unknown until Muse reports a change.
- Each Concierge Task on Muse keeps about 5 MB of Muse's own built-in files. Storage counts it with the Task, and counts the shared model data once in the Muse Code total. Deleting a Task keeps the shared data.
- Two places in Codex's driver, the JSON-RPC lines and the relay, move to `ensemblr-harness`, since two drivers now use them.
