## Environments: Settings' pane, the Add dialog, ssh's questions, the version-mismatch screens and the sidebar's section.

# The line under the pane's title.
environments-pane-line = The computers Ensemblr works on. Each one runs its own copy of Ensemblr.
# The own Environment, on a Mac.
environments-this-machine-mac = This Mac
# The own Environment, on Linux.
environments-this-machine-other = This computer
# The section holding the list.
environments-list-title = Your computers
# The pane's add button.
environments-add = Add Environment…
# Its tooltip.
environments-add-tip = Connect to another computer over SSH
# What the own Environment's route says.
environments-route-own = On this computer
# A fact value when nothing is known yet.
environments-unknown = Not known yet
# The row's Reconnect button, an icon: its tooltip.
environments-reconnect = Reconnect
# The row's ⋯ button: its tooltip.
environments-more = More actions
# The ⋯ menu: show the log.
environments-show-log = Show Log
# Hide it.
environments-hide-log = Hide Log
# Edit the entry.
environments-edit = Edit…
# Remove the entry.
environments-remove = Remove…
# Nothing in the log yet.
environments-log-empty = Nothing to show. Ensemblr there hasn't said anything.
# The empty list, under the own row.
environments-none-added = No other computers yet. Add one to run agents there, then work on it from here.
# What it explains.
environments-remove-body = Ensemblr stops connecting to it. Nothing on that computer changes: its Workspaces and Sessions stay where they are, and you can add it again.
# Its button.
environments-remove-ok = Remove
# The Cancel button.
environments-cancel = Cancel
# How an Environment stands, as the chip says.
environments-state-ready = Connected
# Connecting.
environments-state-connecting = Connecting
# Can't be reached.
environments-state-unreachable = Can't be reached
# Needs an update.
environments-state-update = Needs an update
# Its title.
environments-add-title = Add Environment
# Its title while editing.
environments-edit-title = Edit Environment
# What it is.
environments-add-body = Ensemblr signs in with your own SSH setup, so a host from your ~/.ssh/config works as it is. Ensemblr must be installed on that computer.
# Field label.
environments-field-host = Host
# Its placeholder.
environments-field-host-placeholder = build-box or build.example.com
# Field label.
environments-field-user = User
# Field label.
environments-field-port = Port
# Placeholder.
environments-field-optional = Optional
# Field label.
environments-field-key = Key file
# The key file's picker.
environments-key-choose = Choose
# No key file.
environments-key-none = Use the default key or the SSH agent
# The Advanced disclosure.
environments-advanced = Advanced
# The remote command.
environments-field-command = Remote command
# Its note.
environments-field-command-note = Leave empty to find Ensemblr on that computer by itself.
# The connect button.
environments-connect = Connect
# While dialing.
environments-connecting = Connecting…
# After a successful connection: the save button.
environments-save = Add
# Save after editing.
environments-save-edit = Save
# Try again after a failure.
environments-try-again = Try again
# The failure's title.
environments-failed = Couldn't connect
# What a form problem says.
environments-problem-host = Enter a host name or an address.
# A host that ssh would read as an option.
environments-problem-host-dash = A host can't start with a dash.
# A bad port.
environments-problem-port = The port is a number from 1 to 65535.
# A user that ssh would read as an option.
environments-problem-user = A user can't start with a dash.
# Their note.
environments-secret-note = Ensemblr passes it to ssh and keeps nothing unless you say so. Nothing is sent to the other computer by Ensemblr.
# The remember switch.
environments-remember = Remember in the keychain
# The field's placeholder.
environments-secret-placeholder = Password
# The passphrase's.
environments-passphrase-placeholder = Passphrase
# Submit.
environments-submit = Continue
# A new host's title.
environments-host-key-title = Trust this computer?
# What it says above ssh's text.
environments-host-key-body = You haven't connected to this computer before. Check that the fingerprint is the one it should have.
# Its button.
environments-host-key-ok = Connect
# Other questions.
environments-other-title = ssh is asking
# Their field.
environments-other-placeholder = Answer
# The mismatch screen's title.
environments-mismatch-title = Versions don't match
# Its action.
environments-mismatch-retry = Check again
# The switcher's tooltip; its label is the Environment's name.
environments-switch-tip = Choose the computer whose settings these are
# A greyed switcher entry's tip.
environments-switch-offline = Not connected
# The Copy button's tooltip, beside the switcher.
environments-copy-tip = Copy these settings to another computer
# The tooltip of a control that picks a file or folder on this computer,
# off while Settings edits another.
environments-pick-elsewhere = Type the path on that computer: this picker only browses this one.
# The Environments section of the sidebar.
environments-section = Environments
# A greyed row's line.
environments-cant-reach = Can't be reached
# Its click.
environments-retry-now = Try again now

## Sentences with names and counts.

# The row's Details disclosure, first part: the version, as in "Version 0.3.0 · 4 addresses · What ssh said". `$version` is the Environment's version.
environments-details-version = Version { $version }
# The row's Details disclosure, last part: a link to what ssh printed.
environments-details-said = What ssh said
# How many network addresses a Machine has, as in "1 address", "4 addresses".
environments-addresses = { $count ->
    [one] { $count } address
   *[other] { $count } addresses
}
# What the Remove dialog asks. `$name` is the Environment's name.
environments-remove-title = Remove { $name }?
# The Duplicate state's chip. `$of` is the name of the Environment it repeats.
environments-state-duplicate = Same Environment as { $of }
# The line after a good connection: what answered. `$machine` is its name, `$version` Ensemblr's version there.
environments-connected-line = Connected to { $machine }, running Ensemblr { $version }.
# A password prompt's title. `$host` is the computer asking.
environments-password-title = Password for { $host }
# A passphrase prompt's title. `$file` is the key file.
environments-passphrase-title = Passphrase for { $file }

## The version-mismatch message, naming the older side.

# The other computer runs the older Ensemblr. `$machine` is its name.
environments-mismatch-environment = { $machine } runs an older Ensemblr. Update Ensemblr there.
# This app is the older side. `$machine` is the other computer's name.
environments-mismatch-app = This app is older than Ensemblr on { $machine }. Update this app.
# The other side said nothing about its version. `$machine` is its name.
environments-mismatch-unknown = { $machine } runs another version of Ensemblr. Update the older one.

## What a failed dial says, in words; ssh's own text goes under it verbatim.

# The other computer's Ensemblr is older than this app. `$machine` is its name.
environments-dial-no-pipe = { $machine }'s Ensemblr is older than this app. Update Ensemblr there.
# The two sides are on different release channels. `$theirs` and `$ours` are channel names.
environments-dial-channel = { $machine } runs Ensemblr's { $theirs } channel and this app is { $ours }. Each channel reaches its own.
# ssh could not reach the computer. `$machine` is its name.
environments-dial-ssh = ssh couldn't reach { $machine }.
# Ensemblr would not start on the computer. `$machine` is its name.
environments-dial-pipe = Ensemblr couldn't start on { $machine }.
# Nothing listens on the computer's socket. `$machine` is its name.
environments-dial-socket = Nothing answers on { $machine }.

## Settings' header and panes.

# In place of a pane while another Environment's settings are on their way. `$machine` is its name.
environments-reading = Reading { $machine }'s settings…
# In place of a pane while that Environment can't be reached. `$machine` is its name.
environments-unreachable = { $machine } can't be reached. Its settings show here once it connects.

## Fallbacks.

# The name of a Machine that has none yet.
environments-another-machine = Another Machine
# The tooltip of the key file's clear button in the Add dialog.
environments-key-clear-tip = Use the default key
