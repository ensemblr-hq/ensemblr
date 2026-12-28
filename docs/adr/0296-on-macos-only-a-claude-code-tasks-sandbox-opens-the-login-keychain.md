# On macOS only a Claude Code Task's sandbox opens the login keychain

Applies to Concierge. Amends [ADR 0055](0055-seatbelt-sandboxes-tasks-on-macos-and-the-proxy-listens-on-a-loopback-port.md).

ADR 0055 lets every sandbox below Full access read and write the login keychain, because Claude Code keeps its sign-in there. Codex ([ADR 0087](0087-a-task-runs-on-claude-code-or-codex-and-codex-runs-through-its-app-server.md)) and Pi ([ADR 0089](0089-pi-is-a-third-harness-run-through-its-rpc-mode-behind-an-approval-extension.md)) came later. They keep their sign-in in files by default, but their Tasks got the same rule, so they could read Claude Code's sign-in and any other item the `security` command may read without asking.

## Decision

**Only a Claude Code Task's profile opens the login keychain's file.** A Codex or Pi Task gets no rule for it, so the deny that covers `~/Library/Keychains` holds at Sandboxed, Folder access and Home access. The rules for macOS's security services and for certificates stay the same for every Harness. Full access doesn't change.

## Considered options

- **Open it for a Codex or Pi that keeps its sign-in there.** The file holds every item, so that exception would hand the Task Claude Code's sign-in too.

## Consequences

In a Codex or Pi Task below Full access on macOS, whatever keeps a secret in the login keychain stops working, as it already does on Linux:

- A Codex set to keep its sign-in in the keychain can't use it.
- Codex keeps the sign-ins of MCP servers in the keychain unless told otherwise, so those servers are signed out.
- A Pi key read through the `security` command can't be read.
- Git's keychain helper and a `gh` token kept in the keychain don't work.

Full access still reaches all of them. Ensemblr doesn't sandbox its Harnesses, so nothing changes there.

## Observed write limitation

On macOS, granting writes to the login keychain file is not enough to save a refreshed sign-in. A throwaway login keychain under a temporary home accepts an item, its update through `security -i`, and a read outside the sandbox. Inside a Claude Code profile, adding the item fails with “Unable to obtain authorization for this operation” (`-60008`). The same failure occurs with the earlier profile. macOS logs `com.apple.Authorization: Server not available` for the sandboxed `security` process; its authorization connection cannot be established.

With only the `com.apple.authd` lookup added, `authd` refuses `system.keychain.create.loginkc`. That right includes `loginKC:showPasswordUI` and is not granted. With the throwaway keychain named by its absolute path and reachable, add and update instead fail with `Operation not permitted`, including with that lookup. A narrow repair has not been established. Neither authorization rights nor new service lookups are added. Until this is resolved, saving a refreshed Claude Code sign-in needs Full access. Codex and Pi remain unable to reach the login keychain below Full access.
