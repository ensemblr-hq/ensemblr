# The daemon restarts only when asked, and waits for running Tasks

Amended by [ADR 0269](0269-the-updater-holds-the-one-gate-for-new-work-and-a-harness-session-is-one-object.md).

A new Concierge binary doesn't replace a running daemon. The daemon holds Tasks, each with a `claude` child, so it can't be swapped without ending them. A Nix profile switch, a package manager upgrade or a new AppImage downloaded next to the old one changes files on disk and leaves the old daemon running until someone restarts it. The UI is the part the user opens, so it is usually the first to run new code. A new UI and an old daemon are the normal state after every update, and ADR 0003 already names keeping the two compatible as the cost of having a daemon.

## Decision

**The protocol version still has to match exactly.** The daemon turns a client on another protocol version away (ADR 0012 and `handshake.rs`), and `PROTOCOL_VERSION` changes with any message. This is the hard rule, and it is unchanged.

**The app version is informational.** The daemon's welcome carries its own version (`0.1.0`), which `concierge-client` now keeps and `Client::daemon_version` returns. The Linux UI compares it with its own as `major.minor.patch`. When the daemon is older it shows a notice that Concierge was updated and its background service should restart. When the daemon is newer it says the app is older and should be restarted from the newer install. A version that doesn't parse, or any difference in a pre-release suffix, is treated as matching, so a development build never nags. When the protocol versions differ, the UI says which side is older from the two numbers: a newer daemon means update the app, an older daemon means restart the daemon.

**Nothing restarts the daemon unasked.** The package managers, the home-manager module (`X-SwitchMethod=keep-old`) and the AppImage installer all leave a running daemon alone. A restart is the user's choice, made in the UI notice or with `concierge daemon restart`.

**A restart waits for Tasks by default.** `Request::RestartWhenIdle { now }` makes the daemon exit once no Task is working or waiting for an answer, checked every half second, with no timeout. It answers `Response::Restarting { waiting }` at once with how many Tasks it waits for. The Task list already carries each Task's status, so the UI counts down from that and needs no new update. With `now` it stops without waiting. `Request::CancelRestart` withdraws a restart that still waits. New turns can start during the wait. The restart happens at the first moment nothing is busy and nothing is coming in: a message being recorded, or a Run being started, counts until its Task shows as working. At that moment, under the same lock the check took, the daemon stops taking new turns and Runs, so none can start in the gap before it stops. A message sent then is refused and can be sent again once the daemon is back; a Trigger that fires then fires after the next start. `Request::RestartStatus` tells a client that connects later whether a restart is pending and how many Tasks it waits for, so a UI reopened during the wait still shows it.

**The daemon exits with status 75.** After the same shutdown as on SIGTERM, a requested restart exits with `EX_TEMPFAIL`. It isn't zero, so `Restart=on-failure` in the shared unit template starts the new binary after `RestartSec`; no `RestartForceExitStatus` is needed. A launchd agent with `KeepAlive` does the same.

**Stopping Tasks loses nothing that wasn't already lost.** Shutdown ends each Task's `claude` and records a turn in progress as interrupted. A Task whose history shows Claude worked on it starts its next `claude` with `--resume`, so it continues the same session on its next message (`registry.rs` and `crates/concierge-daemon/tests/it/daemon.rs`). "Restart now" therefore costs the turn in progress and nothing else.

**A daemon too old to be asked is restarted through its unit.** Its protocol is different, so it won't talk to the UI at all. For that case only, the UI runs `systemctl --user restart concierge-daemon.service`, from a background thread, and shows what systemctl said if it fails. The notice warns that working Tasks stop and continue with the next message.

## Considered options

- **Restart the daemon from the package.** A home-manager activation or an AppImage start could restart the daemon whenever its binary changes. It would end every running Task at an arbitrary moment, including an Automation's Run in the middle of the night. Letting the user choose, with waiting as the default, costs one click.
- **Block new turns while a restart waits.** That guarantees the restart happens, but it also makes the user's Chat refuse to answer for as long as another Task runs. The restart is a convenience, not an emergency, so it waits for a gap.
- **Add a timeout to the wait.** A Task waiting for an approval nobody answers would then be stopped without anyone choosing it. The notice shows what is being waited for and offers "Restart now", so the user can decide.
- **Make the daemon able to hand its Tasks to a new process.** `claude` children belong to the daemon's process group and sandbox, so this needs much more than a restart, and `--resume` already gives the same result at a lower price.
- **Compare versions in the daemon.** The daemon can't know which UI binary is newer than itself, and the Mac app's version is independent of the daemon's. The comparison is presentation, so it lives in each UI.

## Consequences

- A UI updated under a running daemon works as before. Nothing is lost until the user restarts the service.
- Adding a request here doesn't change `PROTOCOL_VERSION` on its own; the version moves with the phase's other messages while the branch is unreleased.
- `Welcome.daemon` is now part of what clients rely on, so its shape stays frozen with the rest of the handshake.
- The CLI has `concierge daemon restart [--now] [--cancel]`. The Mac app can show the same notice through the same calls, which `concierge-ffi` can expose.
- A systemd unit stopped by `systemctl --user stop` isn't restarted by this. Only a daemon that runs under a supervisor comes back; started by hand, it exits and stays gone.

Update (ADR 0063): The macOS app is the GPUI app, so it shows the same notice through the same calls. `concierge-ffi` no longer exists.

Update (ADR 0064): The restart for a daemon too old to be asked goes through the app's `service` module: `systemctl --user restart` on Linux, `launchctl kickstart -k` on macOS. The same notice button now also shows when a daemon answers badly. The app starts a daemon that isn't running without being asked, which stops no Task, so a unit stopped with `systemctl --user stop` comes back while the app runs.
