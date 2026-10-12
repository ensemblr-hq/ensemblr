# A headless daemon owns Tasks and Automations; the UIs are thin clients

The shared Rust core runs as its own headless process: a launchd agent on macOS and a systemd user unit on Linux. It owns every Task, every `claude` child process, the Automation scheduler and storage. The SwiftUI app and the Linux UI connect to it over a local socket and only present what it tells them.

We picked this over linking the core into each UI as a library, which would have been faster and avoided IPC. With the daemon, a UI crash or restart doesn't kill running Tasks, Automations fire whether or not a UI is open, and a CLI or other client can attach later. The cost is an IPC layer and a second resident process, plus the work of keeping the daemon and the UI on compatible versions.

Both UIs talk to the daemon through one shared Rust client crate. The Linux UI links it directly and the SwiftUI app reaches it through UniFFI, so the wire protocol has a single implementation and stays internal.

The UI process is resident as well. It starts at login with its windows hidden and owns the tray or menu-bar icon, which keeps the Quick panel instant and leaves the daemon free of any UI or toolkit dependency. The price is one more process sitting in memory.

Update (ADR 0063): The macOS UI is the GPUI app, not a SwiftUI app, and links `concierge-client` directly like the Linux UI. `concierge-ffi` and UniFFI are gone.
