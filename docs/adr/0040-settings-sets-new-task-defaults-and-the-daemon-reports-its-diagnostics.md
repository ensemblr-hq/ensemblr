# Settings sets what new Tasks start with, and the daemon reports its own diagnostics

The Main window gets a Settings screen (THE-261) with four sections: hotkeys, the defaults new Tasks start with, diagnostics, and About. Three parts of it need decisions. The defaults have to coexist with ADR 0032, where the daemon remembers the Access level and Approval mode the user last switched a Task to. Diagnostics shows state that only the daemon knows. And shortcuts are partly the desktop's and partly the app's.

## Decision

**Settings edits the same defaults ADR 0032 remembers, and following the last choice becomes a switch.** `Request::NewTaskDefaults` reads them, and `Request::SetNewTaskDefaults` replaces them. Both answer `Response::NewTaskDefaults` with an Access level, an Approval mode, a list of Grants and `follow_last_choice`. The level and mode keep their meta keys, `new_task_access` and `new_task_approval_mode`. Two keys join them: `new_task_grants`, the Grants as comma-separated words, and `new_task_follow_last`, `true` or `false`. With `follow_last_choice` on, which it is unless the user turns it off, switching a Task's Access level or Approval mode updates the default exactly as ADR 0032 describes. With it off, the defaults change only from Settings or `concierge defaults`. Grants never follow a Task: a Grant reaches past every sandbox, so the user sets it as a default in one place only.

**A new Task gets the default Grants its level permits.** `CreateTask.grants` is now optional. A request that leaves it out gets the default Grants, minus any its Access level doesn't permit. That happens when the request names a lower level than the default, or when following the last choice lowered the level after the Grants were set. Dropping a Grant never widens a Task, so nothing is refused. A request that names Grants, even an empty list, gets exactly those, checked as before. Automations keep their own settings: a Run starts with what its Automation says.

**Setting a default is checked like starting a Task.** A Grant the level doesn't permit fails with `GrantNeedsHigherAccess`. A level that needs a sandbox this machine can't run fails with `SandboxUnavailable`, so the user finds out in Settings rather than at their next Chat.

**The user confirms a default that widens, and the sandbox keeps Tasks out.** A default that widens Access, Approval or Grants changes what every Task started after it can do without asking. The UI asks before saving a default that moves to Full access, to Auto, or switches a Grant on, and says in plain words that every new Task gets it. Below Full access no Task can reach the daemon's socket (ADR 0017, ADR 0036), so none can change the defaults through `concierge defaults`. At Full access a Task acts as the user, as ADR 0036 settles for Automations, and the daemon doesn't second-guess it. While a Computer use session runs, the daemon refuses the change outright, because Claude's pointer could make it in the Settings screen.

**The daemon reports its own diagnostics.** `Request::Diagnostics` answers with the daemon's version, process id, start time and socket, where its log goes, the `claude` it runs with that program's version and login state, the login shell's `PATH` it hands `claude` (ADR 0013), whether the sandbox works (bubblewrap and user namespaces, ADR 0016), each Grant's availability, and the paths and sizes of the database, the Projects and the Scratch. The daemon measures the sizes when asked, off its async threads, and leaves a size out when it can't read the place. The answer carries no environment value other than `PATH`.

**The report text is built once, in `concierge-client`.** The text "Copy diagnostics" puts on the clipboard comes from `concierge_client::report`, so the Mac app and `concierge diagnostics` produce the same lines. Each UI adds what only it knows: its own version and build, how it was installed, the GlobalShortcuts portal and layer shell. The report masks anything that looks like a credential: an `sk-…` key, a bearer token, a JWT, a long run of hex or base64, a URL's password.

**In-app shortcuts and the send key belong to the UI.** Each UI has its own keyboard conventions, Ctrl on Linux and Cmd on the Mac, so the Linux UI keeps its keymap and composer send key in `$XDG_CONFIG_HOME/concierge/shortcuts.json`. The daemon never reads it. A shortcut the user never changed isn't written, so a later default still reaches them. Global shortcuts stay the desktop's (ADR 0020). Settings shows the trigger the GlobalShortcuts portal reports, and its Change button calls the portal's `ConfigureShortcuts` where the portal is version 2. The desktop keeps the binding across restarts. Without a portal, Settings shows the command to bind by hand.

**About reads the build from the environment at compile time.** The Nix package and the AppImage build set `CONCIERGE_GIT_COMMIT` and `CONCIERGE_BUILD_DATE`, and a plain `cargo build` without them says "development build". How Concierge was installed is found at run time: `$APPIMAGE` means the AppImage, an executable under `/nix/store` means Nix, anything else is a build from source.

## Considered options

- **Settings replaces remembering.** Fixed defaults would undo what the user asked for in ADR 0032.
- **Settings only edits the remembered values, with no switch.** The next Task switch would quietly overwrite a default the user had just confirmed, which makes the confirmation pointless.
- **Remembering Grants from a Task, like the level and mode.** Turning on Computer use for one job would make every new Task start with it. The user should choose that once and on purpose.
- **Refusing the change from any Task's process,** with the parent-and-session check Computer use's host requests use (ADR 0022). Tasks below Full access can't reach the socket anyway, and a Task at Full access is the user, who can edit the store directly. ADR 0036 turned down the same check for Automations.
- **Building diagnostics from what the client can see.** The UI doesn't know which `claude` the daemon found, what `PATH` it got from the login shell, or how big the Scratch is. Each UI would need its own guess.
- **Keeping the keymap in the daemon.** The CLI has no shortcuts, and Linux and the Mac don't share key names. It's presentation, like the Main window's layout.

## Consequences

- `PROTOCOL_VERSION` is 12.
- `Client::create_task_holding` takes `Option<Vec<Grant>>`. `create_task_at` sends no Grants, and `create_task_with_defaults` sends nothing, so it gets the default Grants.
- `concierge chat` without `--grant` starts with the default Grants. `concierge defaults` shows and sets the defaults, and `concierge diagnostics` prints the daemon's part of the report.
- A Task at Full access can change the defaults with `concierge defaults`, as the user could. A Task below it can't.
- The Mac app (phase 15) gets the same defaults, refusal and report through the same requests.
- The foot of the Linux sidebar holds only the Settings button and, when there is one, the connection problem. The Quit button ADR 0020 put there for a desktop without a tray icon moves to the foot of Settings' section list, shown under the same condition. Quit's shortcut still works from every window.
