# Allowed Programs on this computer run on the host in Full access's sandbox too

Amends ADR 0056 and ADR 0093.

ADR 0056 runs a Task's allowed Programs on this computer on the host below Full access, so the sandbox's limits don't break them. At Full access it left them to `claude`, which has no sandbox to work around there. ADR 0093 then gave a Full access Task with a read-only Folder a sandbox of its own, one that allows everything but writing those Folders, and its Programs started inside it. While Ensemblr is installed every Task gets Ensemblr's root as a read-only Folder, so on such a Mac every Full access Task runs under Seatbelt.

Seatbelt keeps Apple Events from everything in it. Under `sandbox-exec -p '(version 1)(allow default)'`, `osascript` asking Mail for its accounts fails with `-10004`, and the same command outside lists them. No rule in a profile helps, because `(allow default)` already allows everything a profile can. So the `mail-app` MCP server, which drives Mail through `osascript`, failed on every call in Full access Tasks and worked at Home access, where the daemon runs it on the host.

## Decision

Whenever a Task's `claude` runs in a sandbox, its allowed Programs on this computer run on the host, in Full access's sandbox as below it. The plan collects them at every level. At Full access it lets no host or port through the network, since that sandbox has no proxy. A Full access Task without a read-only Folder has no sandbox, and its `claude` still starts them itself.

`HostedPrograms::mcp_config` takes the level. At Full access the sandbox shows the file system where it is, so the pipe starts the init at the init's own path. Below it, the pipe starts the init where the sandbox shows it: `/run/concierge/init` under bubblewrap, its own path under Seatbelt.

A Program set to Ask first stays in the sandbox at every level, as ADR 0056 decided, so on macOS it can't send Apple Events from any sandbox.

## Consequences

- Mail, and any other Program that drives an app through Apple Events, works in every sandboxed Task that runs it on the host. The daemon is responsible for its Apple Events, which ADR 0182's entitlement lets it send.
- On Linux a Full access Task with a read-only Folder hosts its Programs too. Its sandbox shares the machine's network, so the pipe reaches the daemon's port directly.
- `osascript` run from Claude's own shell in a Full access Task with a read-only Folder still fails, because the shell runs in the sandbox. Only the Programs on this computer move out.
- Such a Task runs the catalog probe when it hosts a Program, as below Full access, since its `claude` reports Concierge's definition in place of the user's.
