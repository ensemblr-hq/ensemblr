# Machines sync through a Sync server the user runs, and an Account replaces Pairing

Supersedes ADR 0009. That ADR had a user's Machines pair and sync directly, and turned down a self-hosted server as one more thing to keep running. On 2026-10-13 the requirement grew: Tasks should reach people as well as Machines. A Published copy opens in anyone's browser, and Collaborators work in one Task from their own Machines. Neither works peer to peer. A browser can't reach a daemon, and two people's Machines are rarely online at the same time. Peer to peer also never got past the `Pairing` type in `concierge-core`, so changing course now costs nothing.

## Decision

**A Sync server holds every Account's log.** It is one binary that the user, or their team, runs wherever they like. Each Machine signs in to one Account on one Sync server, sends it the events it writes, and gets back the events it is missing. ADR 0011's identity and order don't change: a Machine still says what it holds as one number per Machine, and the server sends the rest. Machines never talk to each other directly. A Machine with no Sync server syncs nothing and works as it does today.

**What syncs is what ADR 0009 listed, plus each Task's Scratch and Claude Code session.** That is Projects with their Instructions and Memory, Automations, Task history, every Task's Scratch, and the transcript Claude Code needs to `--resume` the Task. Instructions and Memory keep 0009's rule. The daemon tries a 3-way merge first. When the same lines changed on both sides, the newer version wins, the other is kept as `CLAUDE.conflict-<machine>.md`, and the Project shows a badge. Scratch files go up as content-addressed blobs when a turn ends, which is when the daemon lists the Scratch anyway (ADR 0014). A file over the server's size limit stays on its Machine, and the other Machines show it as being there.

**Folder contents never leave their Machine.** A Folder is a path on one Machine. A Project, or a Task that attached a Folder itself, maps each Folder to a path per Machine. On another Machine, an Output in a Folder shows which Machine it is on and has no preview, unless that Folder is mapped there too. When a Task has a Folder this Machine hasn't mapped, the Composer says so before the message goes, and the user maps it or sends without it.

**Any of the Account's Machines can continue a Task.** ADR 0009 opened another Machine's Tasks read-only behind "Continue here". Now the next turn runs on whichever Machine sent the message (ADR 0066), so that step goes away.

**Automations keep their Home machine.** "Run now" from another Machine goes through the server, and the Home machine starts the Run when it next hears from the server.

**The server stores plaintext, and TLS protects it on the wire.** Whoever runs the server can read every Task on it. That drops ADR 0009's end-to-end encryption. The server has to read a Task to render its Published copy, and to pass a shared Task's events to Collaborators without passing anything else. End-to-end encryption would move rendering into browser JavaScript holding a key from the address, and it would need key exchange between Accounts. A lost key would also lose the history. The server is meant to be run by the person or team whose Tasks it holds, the way a company runs its own chat server.

**An Account proves its email address with a one-time code.** Signing up and signing in happen in the app, never in a browser. The user types an email address, the server mails a six-digit code, and the user types the code back. That proves the address, and without it the server's allowed email domains would mean nothing. Each Machine then keeps its own long-lived token. The app lists the Account's signed-in Machines, so one can sign another out. There are no passwords.

**The operator configures the server with a file and manages it with a CLI.** One TOML file covers:

- the allowed email domains
- whether new Accounts can sign up
- SMTP for the codes
- who can open Published copies: anyone with the address, only this server's Accounts, or nobody
- the size limits per file and per Account

The server's CLI runs on its host and lists and removes Accounts and Machines and unpublishes Published copies. The app has no admin role. The server's only web pages are Published copies, and the sign-in in front of them when only Accounts may open them. Codes expire after ten minutes. Code requests and sign-ins are rate-limited per address and per IP. The server speaks plain HTTP for a reverse proxy to put TLS in front of, and by default it listens only on loopback.

**The daemon talks to the server; the app doesn't.** Sync is behaviour, so it lives in the daemon (ADR 0003). The daemon makes HTTPS requests and keeps one WebSocket open for what the server pushes: new events, a turn starting elsewhere, a Run someone asked for. The UIs show synced Tasks the same way as local ones and reach the Account settings through the daemon. A new crate, `concierge-sync`, holds the wire types between the daemon and the server, so `concierge-protocol` stays between the daemon and its clients.

**The server is `concierge-server`, built in this repository.** It is a Rust binary in this workspace, storing its data in SQLite. The server reads the same events the daemon writes, so the two change in the same commit, and one repository keeps that simple. A `server-v<version>` tag publishes it as a Docker image, apart from the app's `v<version>` tags. The image is built by the release workflow, which makes it a second exception to ADR 0019 next to ADR 0024. The flake gets a package for it and a NixOS module.

## Considered options

- **Peer to peer, as ADR 0009 says.** Nothing extra to run, but both Machines have to be online together before changes cross. A browser can't open a Task, and Collaborators' Machines would have to be online at the same time.
- **Peer to peer for the user's own Machines, the server only for sharing.** That means two sync paths to build and keep consistent, all to avoid a server most users would run anyway once they share anything.
- **End-to-end encryption.** See above.
- **Passwords, or browser sign-in through OIDC.** A password with no email check turns the allowed domains into decoration. OIDC needs a browser trip and an identity provider for every server, and sign-up is meant to stay inside the app.

## Consequences

- ADR 0011's consequences for phase 18 move to the server. It refuses a Machine id that is already signed in with another token, which is what a copied database looks like. It also refuses events stamped too far ahead of its own clock.
- The log never deletes (ADR 0011), and now a copy of it lives on a server. Deleting a Task hides it on every Machine, but its events stay on the server. Removing a Task from the server for good needs its own decision before phase 19 ships.
- Claude Code files a session under a path built from the working directory. A Scratch or Project directory has a different path on each Machine (`/home/…` on one, `/Users/…` on another). The daemon has to put a synced transcript where the local `claude` looks for it.
- `Pairing` in `concierge-core` goes away, and so does the term.
- Concierge doesn't need a Sync server. Without one, everything stays on the Machine.

Update (ADR 0097, 0098): a Machine signs in to several Accounts, at most one per Sync server, and each Project, Task, Automation and Skill lives in one of them or on This Machine only. The server no longer stores plaintext: Machines encrypt every payload and blob before they send them, and Published copies are rendered and encrypted on the Machine.
