# Tasks below Full access need bubblewrap and unprivileged user namespaces

On Linux, every Task below Full access runs `claude` inside bubblewrap (`bwrap`). bubblewrap builds the sandbox from Linux namespaces: a mount namespace that shows only what the Access level reaches, an empty network namespace, and its own process, IPC and host-name namespaces. Without root it needs unprivileged user namespaces, and some systems turn those off or restrict them. Ubuntu 24.04 lets a program create one only when an AppArmor profile allows it, and older Debian kernels have `kernel.unprivileged_userns_clone`.

The daemon checks once, at start. It tries each `bwrap` it can find, on the login shell's `PATH`, then on its own, then `/usr/bin/bwrap`, by starting a minimal sandbox that runs `concierge-sandbox-init --check`, and keeps the first that works. A distribution's own `bwrap` may be allowed where Nix's is refused. If none works, the daemon runs anyway. Tasks at Full access start as before, and a Task below it fails to start with the reason and what to change, judged from `/proc/sys`: the AppArmor sysctl on Ubuntu, `kernel.unprivileged_userns_clone` on Debian, `user.max_user_namespaces` where it's zero, or installing bubblewrap when there's none.

## Considered options

- **Landlock when user namespaces are blocked.** Landlock needs no namespace and no privilege, and Ubuntu 24.04's kernel has it. It can't give the sandbox a network of its own: its network rules filter TCP ports, not addresses, so a Task could reach any host on the proxy's port, and UDP stays open, as do abstract Unix sockets before kernel 6.12, where the X server and the D-Bus session bus listen. It can't hide part of a granted tree either, so Home access without `~/.ssh` would need a rule for every other entry of the home directory. And it would be a second sandbox to build, test and keep in step with the first. The users it would help can lift the restriction or add a profile in a minute, and the message tells them how.
- **Shipping a setuid `bwrap`.** It works without user namespaces, but a setuid binary we install and keep patched is a bigger risk than the restriction it gets around.

## Consequences

- The escape tests in `concierge-sandbox` run a real sandbox. CI lifts Ubuntu's AppArmor restriction for the job and sets `CONCIERGE_REQUIRE_SANDBOX=1`, so a sandbox that can't start fails the tests instead of skipping them. Locally, without user namespaces, they skip and say why.
- `concierge-sandbox-init` has to be installed next to `concierge-daemon`. Phase 11 packages both. An AppArmor profile for the packaged `bwrap` would let Ubuntu users keep the restriction on.
- The Nix dev shell provides `bwrap` on Linux.
- ADR 0019 takes the tests out of CI: `just signoff` sets `CONCIERGE_REQUIRE_SANDBOX=1` now, on the developer's machine.
