# The Mac daemon and app may send Apple Events

Amends ADR 0067.

ADR 0067 signs Concierge.app with the hardened runtime and no entitlements, because nothing in it needed an exception. Tasks now need one. A Task drives other apps through AppleScript: the `mail-app` MCP server reads Mail this way, and Claude runs `osascript` against Mail, Finder and System Events. On a bundled build every Apple Event that reads data failed with `-10004`, even in a Full access Task, while the same MCP server worked from `claude` in a terminal. Only events that need no permission, such as asking Mail for its version, went through.

The cause is in the signature. The daemon runs as the launch agent `dev.soldunov.concierge.daemon` and starts `claude`, which starts the MCP servers, so macOS holds the daemon responsible for the Apple Events they send. Under the hardened runtime, a responsible program without `com.apple.security.automation.apple-events` may not send them. And with no `NSAppleEventsUsageDescription` in the bundle, macOS never shows the Automation prompt that would let the user allow them.

## Decision

**The daemon and the app are signed with `packaging/macos/app.entitlements`, which holds one entitlement: `com.apple.security.automation.apple-events`.** `sign.sh` signs `concierge-daemon` with it, and then the app, whose main executable is `concierge-app`. The other helpers (`concierge-sandbox-init`, `concierge-computer-use-mcp` and the `concierge` CLI) send no Apple Events and stay without entitlements. The app reads the Apple Event that opened it at login (`login_item.rs`), but reading needs no entitlement; it carries one in case it ever sends.

**`Info.plist` says why: "Tasks can control other apps, such as Mail, when you allow it."** macOS shows that sentence in the Automation prompt, the first time a Task's Apple Events reach each app. The user decides per app, and System Settings › Privacy & Security › Automation keeps the answers. The entitlement only lets the daemon ask.

**`just check` and `just ci` run `packaging/macos/tests/concierge.sh`**, a shell test that runs on Linux too. It fails if the entitlement, its use in `sign.sh` for the daemon and the app, or the usage string goes missing.

The rest of ADR 0067 stands: hardened runtime, no App Sandbox, the same identifiers every build.

## Consequences

- A user who installs the new build gets an Automation prompt per app the first time a Task drives it. An ad hoc build changes its signature with every rebuild, so macOS asks again after each one (ADR 0067). A Developer ID build keeps the answers.
- Below Full access a Task runs under Seatbelt, and the profile `ensemblr-sandbox`'s `Reach` builds for it decides on its own whether the Task may reach the Apple Event server. This ADR doesn't change it.
- Ensemblr signs its app with its own entitlements file (ADR 0142); this decision doesn't touch it.
