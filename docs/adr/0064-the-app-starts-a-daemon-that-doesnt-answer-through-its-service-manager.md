# The app starts a daemon that doesn't answer through its service manager

The daemon runs as a systemd user unit on Linux and a launchd agent on macOS (ADR 0003), and that service manager brings it back after a crash or after a restart the user asked for (ADR 0025). It doesn't bring back a unit stopped with `systemctl --user stop`, a launchd agent whose daemon exited cleanly or was never loaded, or a crash loop that hit systemd's start limit. In those cases the app said "The Concierge daemon isn't running" and told the user to run `systemctl --user start concierge-daemon`. It said so on macOS too, where that command doesn't exist.

## Decision

**When nothing answers on the socket, the app asks the service manager to start the daemon.** It asks at once when a connection attempt finds nothing listening. When an open connection drops, it waits 10 seconds first: a restart the user asked for comes back in about two (`RestartSec`, `ThrottleInterval`), and the service manager handles that one. The app asks again every 15 seconds for as long as nothing answers, and stops when the daemon answers. "Try again" asks again at once.

**Each platform asks its own service manager.** On Linux the app runs `systemctl --user start concierge-daemon.service`. On macOS it looks for the agent `dev.soldunov.concierge.daemon` in the user's `gui/<uid>` domain with `launchctl print`. A loaded agent gets `launchctl kickstart`. An agent that isn't loaded is bootstrapped from `~/Library/LaunchAgents/dev.soldunov.concierge.daemon.plist`, and its `RunAtLoad` starts the daemon. Without that file, the app says the agent isn't installed. The commands run on a blocking thread of the app's runtime, so the UI never waits for them. "Restart daemon" goes through the same module, as `systemctl --user restart` or `launchctl kickstart -k`.

**The notice follows the attempt.** While the app starts the daemon, the banner says "Starting the Concierge daemon…" and has no button. When the service manager refuses, the banner shows what it said. When the daemon was started and still doesn't answer by the next attempt, the banner says it stops right after it starts and points at its log: `journalctl --user -u concierge-daemon` on Linux, `~/Library/Logs/Concierge/daemon.log` on macOS. No notice names a command from the other platform.

**A daemon that answers badly isn't restarted unasked.** When something answers but the handshake or a frame goes wrong, the notice offers "Restart daemon" next to "Try again". A restart stops working Tasks, so ADR 0025's rule stands: only the user restarts a running daemon. Starting one that isn't running stops nothing.

## Considered options

- **Spawn the daemon binary from the app.** This works without a unit or an agent, but the daemon would run outside any service manager: nothing restarts it after a crash, and nothing keeps its log. ADR 0003 keeps it under the service manager.
- **Tell the user what to run, with the right command for each platform.** That fixes the macOS notice, but the user still opens a terminal for something the app can do itself.
- **Start the daemon only when the user clicks "Try again".** The user has to notice the banner and find the button. Doing it unasked costs one `systemctl` or `launchctl` call every 15 seconds while the daemon is down.
- **Clear systemd's start limit with `reset-failed` before each start.** A daemon in a crash loop would then be started forever. Without it, systemd refuses until the limit's window passes, and the banner shows its refusal.

## Consequences

- This is behaviour in the UI, where ADR 0003 puts behaviour in the daemon. Nothing else can do it, because the daemon isn't running, and since both platforms run the same app (ADR 0063) it is still written once.
- A daemon stopped with `systemctl --user stop`, or with `just daemon-stop` on Linux, comes back within seconds while the app runs. To keep it stopped, quit the app as well. On macOS, `just daemon-stop` also removes the plist, so the app says the agent isn't installed.
- Only the running app sets up the service manager. Tests build the app's state without it, so `just test` never starts the developer's own daemon.
- When the signed Mac app registers its agent with `SMAppService` (phase 16), the macOS module registers it again instead of bootstrapping a plist from `~/Library/LaunchAgents`.
