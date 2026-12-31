## Settings > Diagnostics: the daemon, the agents, this machine, storage and logs.

# Line under the pane's top, beside the Refresh button.
diagnostics-intro = What Concierge, its Harnesses and this machine report right now.

# Button that reads the diagnostics again; keep it short.
diagnostics-refresh = Refresh

# Alert when the diagnostics couldn't be read. { $reason } is why.
diagnostics-read-failed = Couldn't read the diagnostics: { $reason }

# Row label: the daemon (the background service) and, in Logs, where its log goes.
diagnostics-row-daemon = Daemon

# Row label: a version number.
diagnostics-row-version = Version

# Row label: how long the daemon has run.
diagnostics-row-running-for = Running for

# Row label: the daemon's process.
diagnostics-row-process = Process

# Row value: the daemon's process id. { $pid } is the number.
diagnostics-process-pid = pid { $pid }

# Row label: the daemon's socket path.
diagnostics-row-socket = Socket

# Button that restarts the daemon's service; keep it short.
diagnostics-restart-service = Restart service

# Button that cancels a restart waiting for working Tasks; keep it short.
diagnostics-cancel = Cancel

# Note above the command that restarts the daemon from a terminal; it ends in a colon because the command follows.
diagnostics-restart-note = Waits for working Tasks to finish, as this does in a terminal:

# Row label: the program a Harness runs.
diagnostics-row-program = Program

# Row label: whether a Harness is signed in.
diagnostics-row-signed-in = Signed in

# Row label: a sign-in the daemon started.
diagnostics-row-sign-in = Sign-in

# Status word when Claude Code isn't found; one or two words.
diagnostics-not-found = Not found

# Reason under "Not found" for Claude Code. "claude" is the program's name.
diagnostics-not-found-reason = Install Claude Code, or put claude on your PATH.

# Row label: the sandbox that confines Tasks.
diagnostics-row-sandbox = Sandbox

# Row label: the Wayland layer shell (Linux only).
diagnostics-row-layer-shell = Layer shell

# Row label: the display server, Wayland or X11 (Linux only).
diagnostics-row-display-server = Display server

# Row label for the global hotkey on macOS.
diagnostics-row-hotkey-macos = Global hotkey

# Row label for the global hotkey on Linux: the GlobalShortcuts portal.
diagnostics-row-hotkey-linux = GlobalShortcuts portal

# Section title: what this computer supports.
diagnostics-section-machine = This machine

# Section title: the login shell's environment.
diagnostics-section-environment = Environment

# Line under the Environment title.
diagnostics-environment-line = Every agent runs with your login shell's environment. Diagnostics shows only its PATH.

# Row value when the daemon found no login shell PATH. PATH is the environment variable's name.
diagnostics-path-none = The daemon's own: it found no login shell PATH.

# Section title: where Concierge keeps its data.
diagnostics-section-storage = Storage

# Size line under a storage path when the size couldn't be read.
diagnostics-storage-unmeasured = Couldn't measure

# Button that opens the folder holding Concierge's data in the file manager.
diagnostics-open-data-folder = Open data folder

# Storage row label: the database.
diagnostics-storage-database = Database

# Storage row label: the Projects folder.
diagnostics-storage-projects = Projects

# Storage row label: the Scratch folder.
diagnostics-storage-scratch = Scratch

# Section title: where the logs go.
diagnostics-section-logs = Logs

# Tooltip on the button that copies the daemon's log path.
diagnostics-copy-path = Copy the path

# Where the daemon's log goes when it writes to standard error.
diagnostics-log-stderr = Standard error of whoever started it.

# Where the daemon's log goes before the daemon has answered.
diagnostics-log-pending = Shown once the daemon answers.

# Row label: the app's own log.
diagnostics-row-this-app = This app

# Where the app's log goes on Linux; it ends in a colon because a command follows.
diagnostics-app-log-journal = Standard error. Started from the desktop, it usually lands in your session's journal:

# Where the app's log goes on macOS; it ends in a colon because a command follows.
diagnostics-app-log-macos = Standard error, which macOS doesn't keep. To read it, quit Concierge and start it from a terminal:

# Button that copies the whole diagnostics report to the clipboard.
diagnostics-copy-diagnostics = Copy diagnostics

# Note beside the Copy diagnostics button after a copy.
diagnostics-copied-note = Copied. Secrets and environment values other than PATH are left out.

# Note beside the Copy diagnostics button before a copy.
diagnostics-copy-note = For a bug report. Secrets and environment values other than PATH are left out.

# Under the Restart button while the service restarts.
diagnostics-restart-asking = Restarting the service…

# Under the Restart button while the daemon waits for working Tasks. { $count } is how many.
diagnostics-restart-waiting = { $count ->
    [one] Restarting once { $count } Task finishes…
   *[other] Restarting once { $count } Tasks finish…
  }

# Under the Restart button while the daemon restarts.
diagnostics-restart-restarting = Restarting…

# Under the Restart button when the restart failed. { $message } is why.
diagnostics-restart-failed = Couldn't restart the service. { $message }

## Status words: one or two words with a coloured dot.

# Status word: the daemon answers.
diagnostics-word-running = Running

# Status word: the app is connecting to the daemon.
diagnostics-word-connecting = Connecting

# Status word: the daemon doesn't answer.
diagnostics-word-not-reachable = Not reachable

# Status word: nothing is known yet or the daemon said nothing.
diagnostics-word-unknown = Unknown

# Status word: a Harness isn't installed on this Machine.
diagnostics-word-not-installed = Not installed

# Status word: yes, signed in.
diagnostics-word-yes = Yes

# Status word: no, not signed in.
diagnostics-word-no = No

# Status word: a sign-in is waiting for the user in the browser.
diagnostics-word-waiting = Waiting

# Status word: a sign-in failed.
diagnostics-word-failed = Failed

# Status word: something works.
diagnostics-word-available = Available

# Status word: something doesn't work here.
diagnostics-word-unavailable = Unavailable

# Status word: still asking.
diagnostics-word-checking = Checking

# Status word: the global hotkey is turned off.
diagnostics-word-off = Off

## Status reasons: the sentence under a status word.

# Reason: the version of Claude Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-claude = Older than { $oldest }, the oldest version Concierge supports. Update it with "claude update", or the way you installed it

# Reason: the version of Codex, Pi or Muse Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-harness = Older than { $oldest }, the oldest version Concierge supports. Update it the way you installed it

# The same, where the update is offered below. $oldest is the oldest version that works.
diagnostics-too-old-updatable = Older than { $oldest }, the oldest version Concierge supports

# Reason under "Not installed". { $program } is the program's name, such as codex.
diagnostics-not-installed-reason = Concierge picks up { $program } once it's on your PATH

# Reason under "Yes" for Pi: what signed in means for it.
diagnostics-pi-signed-in = It offers models from your providers

# Reason under "No": the sign-in button is above; the command follows after the colon.
diagnostics-sign-in-or-run = Sign in below, or run this in a terminal:

# Reason when a Harness's program isn't installed. { $program } is its name.
diagnostics-program-missing = { $program } isn't installed

# Reason when Claude Code isn't installed. "claude" is the program's name.
diagnostics-claude-missing = claude isn't installed

# Reason under "Yes" for Claude Code. { $how } says how it is signed in.
diagnostics-signed-in-with = With { $how }

# Reason while a sign-in waits. { $target } is the service signed in to.
diagnostics-sign-in-waiting = Signing in to { $target } in the browser

# Reason under the portal's status when its keys can't be changed by the app.
diagnostics-portal-keys = Its keys change in the desktop's settings

# Reason under "Off". { $switch } is an environment variable's name.
diagnostics-hotkey-off = Turned off by { $switch }

# Reason when the compositor has no layer shell.
diagnostics-layer-missing = This compositor has none, so the Quick panel is a normal window

# Reason when the display server is X11, which has no layer shell.
diagnostics-layer-x11 = X11 has none, so the Quick panel is a normal window
