# Ensemblr's daemon owns all behaviour, and its GPUI app is a thin client

In Ensemblr 0.2, behaviour is split between Electron's main process and its React renderer. Several things the app depends on live only in the renderer: board status, AFK, unread marks, the brief a review starts from, linked directories and pending questionnaires. Close the window and they're gone or stale. Quitting stops every agent, which is why it needs a guard that names the chats it would interrupt. Concierge has run as a headless daemon with thin clients from the start (ADR 0003).

## Decision

**`ensemblr-daemon` owns every Project, Workspace, session, terminal and integration.** It runs the Harnesses, the PTYs, git, `gh`, Linear and Infisical, the control layer (ADR 0111) and sync. `ensemblr-app` and `ensemblr-cli` are clients of it, built on `ensemblr-client`, and behave the same whether one, both or neither is open.

**State the old renderer held lives in the daemon.** Board column and order, AFK per session, unread marks, the review brief, linked directories, pending questionnaires and the follow-up queue are the daemon's, stored in its log or store. Whether each one syncs to other Machines follows ADR 0113.

**The app keeps only view state and composer drafts.** Which panel is open, scroll positions, selection and window size are the app's. So is each composer's unsent draft, as in Concierge (ADR 0043). A draft travels to the daemon when it is sent.

**Quitting the app leaves agents running, and the app says so.** There is no quit guard. Closing the last window or quitting shows, when sessions are running, how many will keep going and where they can be seen again. Stopping agents is an explicit action. The daemon stops only when asked, or when the user signs out of the session.

**The app stays in the tray when its window closes, as Concierge does.** A tray icon on Linux and a menu bar icon on macOS show that agents are running and when one needs the user. The icon's menu opens the app or a workspace, and quits. The tray and the open-at-login choice (ADR 0081) live in a shared crate both apps use.

**One daemon per user, one app instance.** A second launch of the app focuses the running one. A second daemon refuses to start while the first holds the socket.

**Clients talk length-prefixed JSON over a Unix socket.** It is the same framing as ADR 0012, on Ensemblr's own socket path (ADR 0106). The protocol has requests, answers and subscriptions. A subscription streams coalesced updates for what the client shows (ADR 0108): the full stream for a visible session, and only status for the rest.

## Considered options

- **Keep behaviour in the app process, as Electron did.** Agents would die with the window. Every second client, the CLI or the Concierge Bridge (ADR 0112), would need the app to be open.
- **An in-process daemon thread inside the app.** One binary is simpler to ship, but quitting the app would still stop agents, and a UI stall would stall the agents' event handling with it.
- **A web socket on loopback for the app.** A Unix socket needs no port, no token for the app itself, and is reachable only by the user. The control layer has its own loopback server, because the Harnesses' MCP clients need HTTP (ADR 0111).

## Consequences

- An app crash loses nothing but view state. The next launch shows the same sessions, terminals and board.
- Every feature is a daemon feature first. A phase that builds a view also builds the requests and subscriptions behind it, with tests that run without the app.
- `ensemblr-cli` can do anything the app can, which also makes it the benchmark's client before the app exists (ADR 0108).
- Notifications come from the daemon's events, so they still arrive when no window is open, as long as the app is running.
- The daemon has to start fast and stay light while idle, since it runs all the time (ADR 0108).

Update (ADR 0189, 0190): the app holds one connection per Environment. The Unix socket stays the way in on the daemon's own Machine and over SSH, and an Environment whose Machine joined a Fleet also listens on a TCP port. Sync no longer runs in Ensemblr's daemon.
