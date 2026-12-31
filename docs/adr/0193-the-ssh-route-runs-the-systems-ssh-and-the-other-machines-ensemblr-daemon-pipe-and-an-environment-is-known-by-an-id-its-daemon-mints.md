# The SSH route runs the system's `ssh` and the other Machine's `ensemblr daemon pipe`, and an Environment is known by an id its daemon mints

Amends ADR 0190. Amended by ADR 0323: a client asks a daemon on another Machine for a sign of life while its connection is quiet.

ADR 0190 has the app log in to another Machine over SSH and talk to that Machine's daemon through its Unix socket, and leaves the way to do it for the phase. The app also has to keep several Environments apart. A Machine can be reached by a host name today and an address tomorrow, a Machine with two Channels hosts two Environments, and a disk image copied to a second Machine carries everything with it. The app's list of Environments needs a key that none of those change.

## Decision

**The app runs the system's `ssh`.** It starts `ssh` with the Machine's host, user, port and key, and `ssh` runs `ensemblr daemon pipe` there. The command starts that Machine's daemon the way `connect_or_start` does, through its Channel's launchd agent or systemd unit, then copies its own stdin and stdout to the daemon's socket. The app speaks ADR 0105's protocol over the child's stdin and stdout, with its exact version check. A library such as `russh` would read only part of the user's `~/.ssh/config`, so a server reached through a jump host, an agent or a security key would fail in Ensemblr and work in the user's terminal. `ssh` also keeps `known_hosts` the user's: the app never passes `StrictHostKeyChecking=no`, and a changed host key fails with `ssh`'s own message.

**An installed unit is the only way its daemon starts.** `connect_or_start` asks systemd to start the unit and waits for the socket, because `systemctl start` returns before the daemon listens. It starts a daemon of its own only when no unit is installed, `systemctl` isn't there or a variable moved the places. A unit that doesn't bring a daemon up is reported, since a daemon started in its place would run without the unit's environment, outside the service and inside the `ssh` session.

**The client reaches a daemon through a `Dial`.** A `Dial` opens a pair of read and write halves and describes what it reaches. The client calls it again each time its connection drops. The Unix socket and the `ssh` child are two `Dial`s, and the Fleet's encrypted stream (ADR 0192) is a third. The handshake and everything after it are the same on each.

**The pipe writes a banner first.** The remote command runs under the user's login shell, whose profile may print before it. `ensemblr daemon pipe` writes `ENSEMBLR-PIPE 1 <channel>` as the first line it owns, or `ENSEMBLR-PIPE-FAILED` with a JSON body and exits when no daemon could be made to answer. The app discards bytes until it sees one, for at most 64 KiB. The failure carries the daemon log's last lines, read and redacted on that Machine, so the app shows why the daemon is down without a second connection. A banner for another Channel, or no `daemon pipe` at all, is reported as that, not as a protocol error.

**The default remote command asks the login shell for the user's `PATH`:** `exec "$SHELL" -lc 'exec ensemblr daemon pipe'`, with a per-Environment override for a Channel whose CLI has another name or path. Nix and Homebrew are often missing from a non-login shell's `PATH`, and macOS reads little in a non-interactive one.

**`ssh` asks for passwords through the app.** The app starts `ssh` with `SSH_ASKPASS` set to its own executable, `SSH_ASKPASS_REQUIRE=force` and one variable naming a private socket and a one-time token. Its `main` answers an askpass call before anything else starts. The app answers from its keyring (ADR 0125) or asks the user, and a first-time host key is shown to the user as `ssh`'s own prompt. The secret never reaches the Environment.

**Reconnects reuse one login.** The app passes `ControlMaster=auto`, `ControlPersist=10m` and a `ControlPath` under its run folder, using `%C` to stay under macOS's 104-byte limit on socket paths. A dropped connection re-dials with backoff and doesn't log in again each time.

**An Environment is known by an id its daemon mints.** The first time a daemon starts it writes a UUID v7 to `<data>/environment-id` and reads it afterwards. `Status` reports it, with the Machine's name, the home folder of the user the daemon runs as and the addresses of its interfaces. The app keys everything it keeps for an Environment by that id, not by its host string, its Machine's name or a Fleet key. One Environment reached over SSH today and over the Fleet later stays one entry. An SSH entry that reaches the app's own Environment, or another entry's, is shown as the same Environment and folds nothing in. Two Machines that answer one id because a disk was copied are shown as such, with the file to delete, and nothing changes the id by itself.

**Nothing crosses as a path.** An app on another Machine can't open a path the daemon sends, so each thing it draws or opens is read as bytes in chunks (`Request::Blob`), under the same reach checks the daemon makes before it hands out a path. A file from the app's disk goes to an Environment through an upload that is checked by hash at the end, and a folder on the Environment is chosen in a browser the app draws over a listing the daemon sends. This is protocol version 28.

**A mismatch names the older side.** The client holds both versions, and versions only rise (ADR 0174), so the smaller one is the older. The error says whether to update Ensemblr on the other Machine or the app.

## Considered options

- **`russh` in the app.** It needs no `ssh` on the Machine and gives the app control of the connection. It reads only part of `~/.ssh/config`, brings a second generation of RustCrypto crates and release-candidate pins that `deny.toml` would have to warn about, and makes the app responsible for known hosts. It stays the fallback behind the same `Dial` for a target without OpenSSH.
- **A forwarded socket, `ssh -L`.** The app would have to guess the other Machine's run directory, which differs by platform and by Channel, since `ssh` doesn't expand `~` or variables in a remote socket path. It would still need a second command to start the daemon.
- **An id the app mints for each entry.** It would work without a change to the daemon. The same Environment reached over SSH and over the Fleet would be two entries, and the app couldn't tell that the user added their own Machine as `localhost`.
- **The Machine's name or its host as the key.** Both repeat and change.
- **Regenerating a copied disk's id.** A daemon can't tell a copied disk from a restored backup, and a wrong guess would split one Environment into two.
- **Sending a path and sharing the disk.** Each Machine would have to mount the other's, which ADR 0189 rules out.

## Consequences

- Every Machine the app reaches over SSH needs Ensemblr installed (ADR 0190) and a current enough `ensemblr` to have `daemon pipe`. An older one is reported as older than the app.
- A first-time host key and a password both go through the app's askpass, so a Dev app can't answer a Release `ssh`. The variable is per Channel and is checked before the single-instance claim.
- A headless Linux server needs `loginctl enable-linger` for its user service to outlive the SSH session.
- The protocol grows by one request family for bytes, one for uploads, a folder listing, a log tail and the Environment's facts in `Status`. Base64 in JSON costs a third more bytes than the files themselves, which is fine for the files an attachment holds and is measured in the phase's bench run.
- Anyone who can log in as the user already controls the daemon, so the id needs no new trust, and listing a folder is as wide as a terminal on that Environment.
- The app keeps the Environments it saves in its own file beside its layout, not in a daemon setting (ADR 0190). It saves an SSH entry only after one successful connection.
