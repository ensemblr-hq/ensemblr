## The Fleet's words: the Settings section, "Add to My Fleet", Remove and what a Fleet route says when it fails.

fleet-section-title = Fleet

# The note under the Fleet section's title.
fleet-section-note = Machines in your Fleet reach each other's Environments without logging in, and share their Linear, Kaneo and Infisical accounts, Secret rows and each repository's issue links. Each Machine keeps its own key.

# Heading of the card describing this computer.
fleet-this-title = This Machine

# Status when this Machine is in no Fleet.
fleet-not-joined = Not in a Fleet

# Explains how to join a Fleet.
fleet-not-joined-body = Join from an Environment you reach over SSH with Add to My Fleet. Both Machines get a key and learn each other's addresses.

# Status when this Machine is in a Fleet.
fleet-in-fleet = In the Fleet

# This Machine's key fingerprint, with its label. $fingerprint is the fingerprint.
fleet-fingerprint = Fingerprint { $fingerprint }

# Heading of the listening choice.
fleet-listen-title = Listening

# Listening choice: every network interface.
fleet-listen-all = Every interface

# Listening choice: only chosen addresses.
fleet-listen-chosen = Chosen addresses

# Listening choice: not listening.
fleet-listen-off = Off

# Explains the "Every interface" choice.
fleet-listen-all-note = Any Machine in the Fleet can connect, on any network this Machine is on.

# Explains the "Chosen addresses" choice.
fleet-listen-chosen-note = Only these addresses accept Fleet connections.

# Explains the "Off" choice.
fleet-listen-off-note = Nothing connects here. This Machine can still reach the others.

# Warning when "Chosen addresses" has no address ticked.
fleet-listen-none-chosen = No addresses yet. Pick at least one, or nothing listens.

# Label before the addresses this Machine listens on.
fleet-listening-on = Listening on

# The disclosure that holds the port and the hostnames.
fleet-reach-title = Port and hostnames

# Label of the port field.
fleet-port = Port

# Error under the port field when the typed port is not a number from 1 to 65535.
fleet-port-problem = A port is a number from 1 to 65535.

# The port field while it is empty: the Channel picks one.
fleet-port-placeholder = Default

# Heading of the hostnames list.
fleet-hostnames-title = Hostnames

# Explains what hostnames are for.
fleet-hostnames-note = Names other Machines can try when an address changes, such as a name from DNS or a tailnet.

# Example hostname in the empty hostname field; keep it as a plausible example name.
fleet-hostname-placeholder = mac-studio.tailnet.ts.net

# Button that adds a typed hostname; keep it short.
fleet-hostname-add = Add

# Tooltip of the button that removes a hostname.
fleet-hostname-remove-tip = Remove this hostname

# Shown when no hostname was added.
fleet-hostnames-none = No hostnames added.

# Heading of the list of Machines in the Fleet.
fleet-members-title = Members

# Shown when the Fleet has no other Machine.
fleet-members-none = No other Machines yet.

# Badge on the row that is this Machine; keep it short.
fleet-member-you = This Machine

# A member's status: it answers.
fleet-member-reachable = Reachable

# A member's status: it doesn't answer.
fleet-member-unreachable = Not reachable

# A member's status while it is being checked.
fleet-member-checking = Checking

# Which Machine added a member. $name is that Machine's name.
fleet-added-by = Added by { $name }

# A member's ⋯ button: its tooltip.
fleet-more = More actions

# Button that adds an Environment's computer to My Fleet.
fleet-add-to-fleet = Add to My Fleet

# Note shown on a Mac before the first add.
fleet-add-mac-note = The first time, macOS asks whether to allow incoming connections. Allow it, or the other Machines can't reach this one.

# Button label while adding; keep it short.
fleet-adding = Adding

# Tooltip of "Add to My Fleet".
fleet-add-tip = Both Machines join the Fleet, and each learns how to reach the other.

# Headline when adding failed; a reason may follow.
fleet-add-failed = Couldn't add it to the Fleet.

# Toast after a Machine was removed.
fleet-removed-from-fleet = Removed from the Fleet

# A member's status, and the reason a route fails, when the Fleet no longer admits it.
fleet-not-admitted = Not in this Fleet any more

# Toast when removing failed.
fleet-remove-failed = Couldn't remove it from the Fleet. Try again.

# Toast when saving a Fleet setting failed.
fleet-save-failed = Couldn't save that. Try again.

# Confirm button of the Remove dialog.
fleet-remove-ok = Remove from Fleet

# Menu item that adds to My Fleet.
fleet-menu-add = Add to My Fleet

# Menu item that opens the Remove dialog.
fleet-menu-remove = Remove from Fleet…

# Menu item that opens the Fleet section of Settings.
fleet-menu-settings = Fleet…

# Route line of an entry reached through the Fleet.
fleet-route-fleet = Through your Fleet

# Route line of an entry with both routes. { $ssh } is the SSH route's text.
fleet-route-fleet-or-ssh = Through your Fleet, or { $ssh }

# Remove dialog title. { $name } is the Machine's name.
fleet-remove-title = Remove { $name } from the Fleet?

# Remove dialog body. { $name } is the Machine's name.
fleet-remove-body = { $name } can't reach any Environment here again until it joins anew.

# Remove dialog, after the body, when the Machine holds something shared. "It" is the Machine.
fleet-remove-forgets = It forgets what your Fleet shares as soon as it hears of this.

# Remove dialog, last, when the Machine added others. { $added } is a comma-separated list of names.
fleet-remove-added = It added { $added }, which the Fleet keeps.

# Why "Add to My Fleet" failed; this computer has no keyring that can keep the key. { $machine } is the Machine's name.
fleet-add-no-keyring-here = { $machine } has no keyring that can keep its Fleet key. Open Settings, Integrations and choose { $choice }, then add it again.

# Why "Add to My Fleet" failed on another computer. { $machine } is its name; keep the command as is.
fleet-add-no-keyring-there = { $machine } has no keyring that can keep its Fleet key. On { $machine }, run `ensemblr secrets use-file-store`, then add it again.

# The headline of a failed add, then the reason. { $reason } is a sentence.
fleet-add-failed-reason = Couldn't add it to the Fleet. { $reason }

# A Fleet route failed: this Machine is in no Fleet.
fleet-tunnel-not-joined = This Machine isn't in a Fleet yet.

# A Fleet route failed: no address answered. { $name } is the Machine, { $tried } the addresses tried.
fleet-tunnel-unreachable = Nothing answered for { $name } at { $tried }.

# A Fleet route failed: the other side runs another Fleet version. { $name } is the Machine, { $theirs } and { $ours } version numbers.
fleet-tunnel-version-theirs = { $name } needs an update: it speaks Fleet version { $theirs }, this side { $ours }.

# Same, when this Machine is the older one.
fleet-tunnel-version-ours = this Machine needs an update: it speaks Fleet version { $theirs }, this side { $ours }.

# A Fleet route failed: the other Machine took too long. { $name } is the Machine.
fleet-tunnel-timeout = { $name } took too long to answer.

# Remove dialog, the heading of what to do if the Machine is lost. { $name } is the Machine's name.
fleet-remove-lost = If { $name } is lost

# Under that heading. "It" is the Machine; the steps are the rows below.
fleet-remove-lost-line = It keeps its copies. These steps make them useless.

# The step for every Linear account, beside their names.
fleet-remove-lost-linear = Disconnect and connect again.

# The step for every Kaneo account.
fleet-remove-lost-kaneo = Replace the API key, or sign out in Kaneo.

# The step for every Infisical Machine Identity.
fleet-remove-lost-infisical = Replace the client secrets in Infisical.

# The shared Secret rows, counted: a row's name, its step under it.
fleet-remove-lost-rows = { $count ->
        [one] { $count } shared Secret row
       *[other] { $count } shared Secret rows
    }

# The step for the { $count } shared Secret rows.
fleet-remove-lost-rows-step = { $count ->
        [one] Replace its value where it came from.
       *[other] Replace their values where they came from.
    }

# Toast, once, after this Machine first synced with its Fleet.
fleet-shared-notice = Your Fleet now shares Linear, Kaneo and Infisical accounts, Secret rows and each repository's issue links. A row that differed between Machines stays on each, marked Only on this Machine.
