# Each app of the user's Codex account is a Connector

Partly supersedes ADR 0087. Codex reaches the apps of the user's ChatGPT account, such as GitHub, Linear, Figma or Gmail, through one MCP server of its own, `codex_apps`. ADR 0087 turned `features.apps` off in every Codex thread because no Connector decided what those apps could reach. So Settings → Connectors listed Claude Code's servers and none of Codex's apps, and a Codex Task couldn't use an app the user had connected in Codex.

## Decision

**Each app is a Connector named `Codex <app>`.** `Codex GitHub` is to Codex what `claude.ai GitHub` is to Claude Code. Settings shows it as GitHub, from Codex, and it is an Online service. Every tool of `codex_apps` names its app in `_meta.connector_name` and `_meta.connector_id`, and is called `<app>.<tool>`. `concierge-codex` reports `codex_apps` as one server per app, with the ids Codex knows the app by and the prefix its calls arrive under, `mcp__codex_apps__github.`. Apps that share a name are one Connector. When `codex_apps` fails or needs a sign-in and lists no app, `concierge-codex` reports it as one server with no ids, and the catalog forgets none of the apps it knew.

**The daemon learns them from Codex.** Once it starts, the daemon runs `codex app-server` in the home directory, as ADR 0094's model probe does, and asks `mcpServerStatus/list` without a thread. That sends no message, costs no API usage and leaves nothing in Codex's history. Each Codex Task's own report updates them too. The catalog keeps them beside Claude Code's servers. A report from Codex adds, updates and forgets only Codex's apps, and a report from Claude Code never forgets one. A Claude Code or Pi Task never gets them.

**A Codex Task gets its apps as its Connectors say.** Concierge no longer turns `features.apps` off. The thread's `config` sets `apps.<id>.enabled = false` for an app that is Off. For every other app, and for `apps._default`, it sets `default_tools_approval_mode = "prompt"`, so Codex asks about every call and the daemon decides each by the Task's Approval mode, as it does for a Claude Code Task. An Ask first app asks the user about every call, and an app that turns out to be Off for a running Task has its calls refused. The daemon matches a call to its app by the app's prefix, not by `mcp__<name>__`. Codex reaches `codex_apps` on `chatgpt.com`, which every Access level lets Codex reach already, so the sandbox gains nothing.

## Considered options

- **`codex_apps` as one Connector.** One switch would turn GitHub, Gmail and Linear on or off together, and Codex lists apps the user never chose, such as OpenAI's own.
- **List the apps but keep them off.** Settings would show switches that change nothing in a Task.
- **Read Codex's files.** The apps come from the ChatGPT account, not from `~/.codex`. `mcpServerStatus/list` reports what Codex actually loads, as `mcp_status` does for Claude Code (ADR 0056).
- **A catalog of Codex's own.** The `Codex ` prefix keeps an app's name apart from Claude Code's servers, so one catalog with a fold that knows which Harness reported holds both.

## Consequences

- The MCP servers in the user's Codex `config.toml` still aren't in the catalog. Their names would collide with Claude Code's in a catalog keyed by name. As ADR 0087 says, only a Connector of the same name that is Off or Ask first applies to them.
- Every call a Codex Task makes to an app reaches the daemon as an MCP approval, including read-only ones. In Auto nobody is asked. An approval setting the user gave one tool or one connected account in their `config.toml` still wins over the prompt, as Codex reads its settings.
- A user who turned `features.apps` off in their own `config.toml` keeps it off, and the catalog forgets the apps the next time Codex reports.
- An app connected after the daemon started shows once a Codex Task reports it, or after the next start.
- A tool without `<app>.` in its name is matched by its whole call name, which a longer one can start with. Every app Codex 0.163 lists names its tools that way.
- Codex doesn't document `codex_apps`' `_meta` or `default_tools_approval_mode` as stable. If a version drops the `_meta`, its apps don't show and its calls are decided by the Approval mode alone.
