# On macOS only a Claude Code Task's sandbox opens the login keychain

Amended by ADR 0324: in a Muse Task's sandbox, the installed `muse` alone opens it too.

Applies to Concierge. Amends [ADR 0055](0055-seatbelt-sandboxes-tasks-on-macos-and-the-proxy-listens-on-a-loopback-port.md).

ADR 0055 lets every sandbox below Full access read and write the login keychain, because Claude Code keeps its sign-in there. Codex ([ADR 0087](0087-a-task-runs-on-claude-code-or-codex-and-codex-runs-through-its-app-server.md)) and Pi ([ADR 0089](0089-a-task-can-run-on-pi-and-other-providers-come-through-it.md)) came later. They keep their sign-in in files by default, but their Tasks got the same rule, so they could read Claude Code's sign-in and any other item the `security` command may read without asking.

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

## Saving an item

Writing the login keychain's file wasn't enough to save an item in it. `security` never writes that file in place: it writes a copy beside it and renames the copy. macOS's C library names the copy `login.keychain-db.sb-<id>-<random>` and reads the id from the `sysctl` `security.mac.sandbox.sentinel`. The profile didn't allow that read, so adding or updating an item failed with `Operation not permitted`.

A Claude Code Task's profile now allows it, with `sysctl-read` only. The id is the same for every program and already shows in the names of such copies. Reading it opens no other file: writing `other.keychain-db`, or a copy named after it, is still refused.

`com.apple.authd` stays out of reach. `security` asks it for the right `system.keychain.create.loginkc` when it can't see the keychain's file, and fails with `-60008` when it gets no answer. With the file in reach it doesn't need `authd` to save an item.

The agent in a Claude Code Task below Full access can now add items to the login keychain and update them through `security`. Before, it could write the file's bytes but not save an item. A Codex or Pi Task still can't do either.

The escape test adds, updates and reads back an item through `security -i`, the way Claude Code saves its sign-in, but it names the keychain's path. Claude Code names none and gets the default keychain. That form isn't tested, because a test of it could write to the login keychain of whoever runs it.
