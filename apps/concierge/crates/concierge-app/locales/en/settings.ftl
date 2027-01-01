
## Settings: the model and state layers (defaults, storage, network, about, shortcuts, skills, open at login, keys)

# Defaults for new Tasks, line at the top of the pane. `concierge chat` is a command; keep it in backticks.
settings-m-defaults-applies-to = Applies to new Tasks from the Main window, the Quick panel and `concierge chat`. Automations keep their own settings.

# Defaults for new Tasks, note under the "Follow my last choice" switch.
settings-m-defaults-follow-note = When you switch a Task's Access level or Approval mode, new Tasks start with it too.

# Note after a change switched Grants off. { $name } is a Grant such as Browser control, { $level } the Access level.
settings-m-defaults-off-one = { $name } is now off: { $level } doesn't permit it.

# Same for several Grants. { $names } is a list of Grants.
settings-m-defaults-off-many = { $names } are now off: { $level } doesn't permit them.

# Confirm dialog title before every new Task starts at Full access.
settings-m-defaults-full-title = Start every new Task at Full access?

# Confirm dialog text for Full access.
settings-m-defaults-full-detail = New Tasks act as you, with no containment.

# Confirm button for Full access.
settings-m-defaults-full-confirm = Use Full access

# Confirm dialog title before every new Task starts in Never ask mode.
settings-m-defaults-never-ask-title = Start every new Task in Never ask?

# Confirm dialog title before every new Task starts in Auto mode.
settings-m-defaults-auto-title = Start every new Task in Auto?

# Confirm dialog text for Auto mode.
settings-m-defaults-auto-detail = New Tasks will go ahead with anything inside their Access level without asking.

# Confirm button for Auto mode.
settings-m-defaults-auto-confirm = Use Auto

# Confirm dialog title before a Grant is on for every new Task. { $grant } is the Grant's name.
settings-m-defaults-grant-title = Start every new Task with { $grant }?

# Confirm dialog text for the browser control Grant.
settings-m-defaults-grant-detail-browser = New Tasks will be able to use your real, logged-in browser.

# Confirm dialog text for the computer use Grant.
settings-m-defaults-grant-detail-computer = New Tasks will be able to see your screen and drive the mouse and keyboard, after you allow it each turn.

# Confirm button for a Grant. { $grant } is the Grant's name.
settings-m-defaults-grant-confirm = Switch on { $grant }

# Access level row note. { $note } is what the level allows, { $names } the Grants it switches off.
settings-m-defaults-level-switches-off = { $note } Switches off { $names }.

# Approval mode row note for Ask.
settings-m-defaults-mode-ask = Asks before each write, shell command and outbound action.

# Approval mode row note for Auto.
settings-m-defaults-mode-auto = Goes ahead, but asks before deleting for good outside the Task's own Scratch.

# Approval mode row note for Never ask. Ask first is a Connector setting.
settings-m-defaults-mode-never-ask = Doesn't stop to ask, except for Connectors set to Ask first.

# Model and thinking level lists, first row: Claude Code's own default.
settings-m-defaults-claude-code-default = Claude Code default

# Model list, shown while Claude Code has not said which models it offers.
settings-m-defaults-models-unknown = The models show up once Claude has started.

# Model list, line under the first row when Claude Code gives no description.
settings-m-defaults-whichever-model = Whichever model Claude Code picks.

# Model list, line under the first row when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-in-use-until = In use until Claude Code offers { $name } again.

# Model list, warning when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-no-longer-offered = Claude Code no longer offers { $name }. New Tasks start on Claude Code's default.

# Model name with the 1M token context suffix. { $name } is the model alias, such as Sonnet.
settings-m-defaults-wide-context = { $name } (1M context)

# Thinking level row, line under Claude Code default.
settings-m-defaults-think-default-detail = Claude Code decides how long to think.

# Thinking level row name.
settings-m-defaults-think-low = Low

# Thinking level row, line under Low.
settings-m-defaults-think-low-detail = Fastest

# Thinking level row name.
settings-m-defaults-think-medium = Medium

# Thinking level row, line under Medium.
settings-m-defaults-think-medium-detail = Balanced

# Thinking level row name.
settings-m-defaults-think-high = High

# Thinking level row, line under High.
settings-m-defaults-think-high-detail = Deeper

# Thinking level row name.
settings-m-defaults-think-xhigh = Extra high

# Thinking level row, line under Extra high.
settings-m-defaults-think-xhigh-detail = Deeper still

# Thinking level row name.
settings-m-defaults-think-max = Max

# Thinking level row, line under Max.
settings-m-defaults-think-max-detail = Deepest

# Storage settings, line at the top of the pane.
settings-m-storage-intro = Your Tasks, and everything Concierge and its Tasks keep on this computer, deleted Tasks included. Files you remove here go to the trash.

# Storage settings, line under the "Clean up deleted Tasks" button: what it takes and what it leaves.
settings-m-storage-cleanup-line = Their Scratch and their agents' session files. Files they made in your Folders or home directory stay: remove those one by one under Tasks.

# Storage settings, line above the list of Tasks.
settings-m-storage-tasks-line = Every live Task, and each deleted Task that still has files on disk, with what it keeps. Check several to delete them together.

# Storage settings, line above the orphans: files that belong to no Task.
settings-m-storage-orphans-line = Scratch folders and Claude Code files that belong to no Task Concierge knows.

# Storage settings, note under the speech models row: what removing them costs.
settings-m-storage-speech-model-note = Dictation downloads the model it needs again the next time it's used.

# Storage settings, tooltip on a disabled Move to trash button for a live Task's Scratch or Claude Code files.
settings-m-storage-in-use = The Task still uses it. Delete the Task to remove it.

# Storage settings, tooltip on a disabled Move to trash button for an Output outside the cleanable folders.
settings-m-storage-outside = It is outside the folders Concierge may clean up.

# Storage settings, title for a Task that has no title yet.
settings-m-storage-untitled = Untitled

# Storage settings, filter choice: all Tasks, live and deleted.
settings-m-storage-shown-all = All

# Storage settings, filter choice: only Tasks that were not deleted.
settings-m-storage-shown-live = Live

# Storage settings, filter choice: only deleted Tasks.
settings-m-storage-shown-deleted = Deleted

# Storage settings, sort choice: largest first.
settings-m-storage-sort-size = Size

# Storage settings, sort choice: latest first.
settings-m-storage-sort-date = Date

# Storage settings, Project filter choice for a Project without a name.
settings-m-storage-unnamed-project = Unnamed Project

# Storage settings, Project filter choice for Tasks in no Project.
settings-m-storage-no-project = No Project

# Storage settings, Project filter button when no Project is picked.
settings-m-storage-all-projects = All Projects

# Dialog title before a deleted Task is removed from the Sync server. { $title } is the Task's title.
settings-m-storage-remove-title = Remove "{ $title }" from the server?

# Dialog text under that title. { $server } is the Sync server's host.
settings-m-storage-remove-note = Its history, files and Published copies are deleted from { $server } for good, and every Machine that has it, yours and those of anyone it was shared with, drops its own copy the next time it syncs. A Machine that hasn't synced since keeps its copy until it does. This can't be undone.

# Task title used inside the remove-from-server question when the Task has no title.
settings-m-storage-untitled-task = Untitled Task

# Line under a Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-active = Active { $when }

# Line under a deleted Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-deleted = Deleted { $when }

# Storage totals bar legend: Task Scratch folders.
settings-m-storage-share-scratch = Scratch

# Storage totals bar legend: files attached to messages.
settings-m-storage-share-attachments = Attachments

# Storage totals bar legend: Outputs kept outside a Scratch folder.
settings-m-storage-share-outputs-elsewhere = Outputs outside Scratch

# Storage totals bar legend: Claude Code session files.
settings-m-storage-share-claude-sessions = Claude Code sessions

# Storage totals bar legend: Codex session files.
settings-m-storage-share-codex-sessions = Codex sessions

# Storage totals bar legend: Pi session files.
settings-m-storage-share-pi-sessions = Pi sessions

# Storage totals bar legend: Muse Code session files.
settings-m-storage-share-muse-sessions = Muse Code sessions

# Storage totals bar legend: downloaded speech models.
settings-m-storage-share-speech-models = Speech models

# Storage totals bar legend: Concierge's database.
settings-m-storage-share-database = Database

# Storage item kind label: a Scratch folder.
settings-m-storage-kind-scratch = Scratch

# Storage item kind label: an Output the Task created.
settings-m-storage-kind-created = Created

# Storage item kind label: an Output the Task changed.
settings-m-storage-kind-changed = Changed

# Storage item kind label: a folder the Task works in.
settings-m-storage-kind-work-folder = Work folder

# Storage item kind label: the folder of downloaded speech models.
settings-m-storage-kind-speech-model = Speech models

# Storage item line when the file is gone.
settings-m-storage-missing = Missing

# Storage item line. { $size } is a size such as 2.1 MB.
settings-m-storage-in-attachments = { $size } in attachments

# Storage item line for an Output or work folder inside the Task's Scratch.
settings-m-storage-in-scratch = In its Scratch

# Summary of files a bulk action moves to the trash, such as "3 items, 2.1 MB".
settings-m-storage-batch-summary = { $count ->
    [one] { $count } item, { $size }
   *[other] { $count } items, { $size }
}

# Count of files, such as "3 items".
settings-m-storage-items = { $count ->
    [one] { $count } item
   *[other] { $count } items
}

# Message after files were moved to the trash. { $size } is the space freed.
settings-m-storage-trashed = { $count ->
    [one] Moved { $count } item ({ $size }) to the trash.
   *[other] Moved { $count } items ({ $size }) to the trash.
}

# Storage settings, tooltip on a deleted Task that can't be picked for bulk cleanup.
settings-m-storage-nothing-to-clean = Only files in your Folders or home directory are left: remove them one by one.

# Line under the list of Tasks. { $count } is how many deleted Tasks it leaves out.
settings-m-storage-hidden-tasks = { $count ->
    [one] { $count } deleted Task with nothing left on disk is hidden.
   *[other] { $count } deleted Tasks with nothing left on disk are hidden.
}

# Storage settings, bulk summary under the list. "Tasks" are Concierge Tasks.
settings-m-storage-bulk-summary = { $count ->
    [one] { $count } Task, { $size }
   *[other] { $count } Tasks, { $size }
}

# Dialog title before deleting one picked Task. { $title } is the Task's title.
settings-m-storage-bulk-delete-one = Delete “{ $title }”?

# Dialog title before deleting several picked Tasks.
settings-m-storage-bulk-delete-many = { $count ->
    [one] Delete { $count } Task?
   *[other] Delete { $count } Tasks?
}

# Dialog text when the one picked Task was deleted already. { $size } is the space its files take.
settings-m-storage-bulk-description-already-one = It was deleted already. Its Scratch and session files ({ $size }) move to the trash. Files it made in your Folders or home directory stay.

# Dialog text when every picked Task was deleted already.
settings-m-storage-bulk-description-already-many = They were deleted already. Their Scratch and session files ({ $size }) move to the trash. Files they made in your Folders or home directory stay.

# Dialog text when the one picked Task is live.
settings-m-storage-bulk-description-live-one = Its conversation goes, and its Scratch and session files ({ $size }) move to the trash. Files it made in your Folders or home directory stay.

# Dialog text when several live Tasks are picked.
settings-m-storage-bulk-description-live-many = Their conversations go, and their Scratch and session files ({ $size }) move to the trash. Files they made in your Folders or home directory stay.

# Dialog text when live Tasks are picked together with exactly one that was deleted already.
settings-m-storage-bulk-description-mixed-one = Their conversations go, and their Scratch and session files ({ $size }) move to the trash. 1 of them was deleted already and has only its files left. Files they made in your Folders or home directory stay.

# Dialog text when live Tasks are picked together with { $already } that were deleted already (two or more).
settings-m-storage-bulk-description-mixed-many = Their conversations go, and their Scratch and session files ({ $size }) move to the trash. { $already } of them were deleted already and have only their files left. Files they made in your Folders or home directory stay.

# Storage settings, row over the list while nothing is picked.
settings-m-storage-select-all = Select all

# Storage settings, row over the list. { $picked } of { $selectable } Tasks are picked and take { $size }.
settings-m-storage-selection-line = { $picked } of { $selectable } selected · { $size }

# Message after Tasks were deleted from the Storage list.
settings-m-storage-bulk-deleted = { $count ->
    [one] Deleted { $count } Task.
   *[other] Deleted { $count } Tasks.
}

# Error when the one live Task could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-one = Couldn't delete the Task. ({ $error })

# Error when some of several live Tasks could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-many = Couldn't delete { $failed } of { $asked } Tasks. ({ $error })

# Delete Task dialog text when the Task's storage was not read yet.
settings-m-storage-deletion-general = Its conversation goes, and its Scratch and session files move to the trash. Files it changed in your Folders stay.

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-scratch = its Scratch ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-claude = its Claude Code session ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-codex = its Codex session ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-pi = its Pi session ({ $size })

# Part of the delete question: the Muse Code session. { $size } is its size, such as 48 KB.
settings-m-storage-deletion-muse = its Muse Code session ({ $size })

# Delete Task dialog text when no files go to the trash.
settings-m-storage-deletion-nothing = Its conversation goes.

# Delete Task dialog text when one thing goes to the trash. { $what } is such as "its Scratch (2.1 MB)".
settings-m-storage-deletion-one = Its conversation goes, and { $what } moves to the trash.

# Delete Task dialog text when two things go to the trash.
settings-m-storage-deletion-two = Its conversation goes, and { $first } and { $second } move to the trash.

# Delete Task dialog, added after the text above when the Task created Outputs outside its Scratch.
settings-m-storage-deletion-with-outputs = { $moved } It also made the files below. They stay unless you check them.

# Network settings, line at the top of the pane: what the lists are for and when a change takes hold.
settings-m-network-applies-to = Applies to every Task and Run below Home access, the next time its agent starts. One already running keeps the hosts it started with.

# Network settings note on what no list can do. `:28981` is a port.
settings-m-network-ports-note = Below Home access, Tasks reach ports 80 and 443 only. For another port, such as Paperless on `:28981`, use Home access.

# Network settings note on why a host on this computer can stay blocked after it was added.
settings-m-network-localhost-note = A name that points only at this computer stays blocked unless `localhost` or its address is listed too.

# Network settings line above the user's own hosts. Folder access and Sandboxed are access levels.
settings-m-network-your-hosts-line = Folder access reaches these. Sandboxed doesn't: it keeps to the hosts its Harness needs.

# Network settings line above a Connector's hosts. Home access, Sandboxed are access levels.
settings-m-network-servers-line = Each Connector reaches its hosts at every level below Home access, Sandboxed included.

# Network settings line above the built-in hosts.
settings-m-network-built-in-line = Every Task gets these already.

# Network settings line above the hosts a Task's proxy refused.
settings-m-network-refused-line = Add a host to let Folder access reach it. Tasks tried these and were refused.

# Alert note when the network settings file is invalid; what is wrong with the file shows under it.
settings-m-network-problem-note = Tasks below Full access can't start until the network settings file is fixed. Open it, fix the problem below, then try again.

# Placeholder of the host field while it is empty.
settings-m-network-placeholder = example.com

# Refusal under the host field when the host is already listed. { $host } is the typed host.
settings-m-network-already-in-list = `{ $host }` is already in this list.

# Refusal under the host field when a listed pattern covers the typed host.
settings-m-network-list-covers = `{ $listed }` in this list already covers `{ $host }`.

# Why text can't be added to a network allowlist. $host is what was typed.
settings-m-network-invalid = `{ $host }` isn't a host name, a `*.` wildcard or an IP address.
# A hint about a `*.` wildcard. $apex is the name after `*.`.
settings-m-network-apex = This covers the subdomains of { $apex }, not { $apex } itself. Add { $apex } on its own if you need it too.
# A warning about a wildcard over a service that hosts anyone's sites. $service is its domain.
settings-m-network-shared-service = { $service } hosts sites for anyone, so *.{ $service } lets Tasks reach every one of them, a stranger's included. List the exact host instead.
# A warning about a wildcard over a top-level domain. $domain is it, without a dot.
settings-m-network-top-level = *.{ $domain } covers every site under .{ $domain }. List the hosts you need instead.

# Refusal under the host field when a built-in host is reached at every access level.
settings-m-network-reached-every-level = Every level reaches `{ $host }` already.

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-every-level-through = Every level reaches `{ $host }` already, through `{ $through }`.

# Refusal under the host field when a built-in host is reached by Folder access.
settings-m-network-reached-folder-access = Folder access reaches `{ $host }` already.

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-folder-access-through = Folder access reaches `{ $host }` already, through `{ $through }`.

# About, and the copied version info: the build of a development build.
settings-m-about-development-build = Development build

# About, "Installed" row: the app was built from source, not installed as an AppImage or from Nix.
settings-m-about-install-mac-app = Mac app
settings-m-about-install-source = Built from source

# Copied version info line. { $build } is a commit and date, or the development build text.
settings-m-about-build-line = Build: { $build }

# Copied version info line. { $install } is AppImage, Nix or the built-from-source text.
settings-m-about-installed-line = Installed: { $install }

# Copied version info line. { $id } is the app id, such as dev.ensemblr.concierge.
settings-m-about-app-id-line = App id: { $id }

# Copied version info line. { $version } is the daemon's version.
settings-m-about-service-line = Background service: { $version }

# Row label in the report's App section.
settings-m-about-row-version = Version

# Row label in the report's App section.
settings-m-about-row-build = Build

# Row label in the report's App section.
settings-m-about-row-installed = Installed

# Row label in the report's App section.
settings-m-about-row-app-id = App id

# Shortcuts settings, command name: start a new chat.
settings-m-shortcuts-label-new-chat = New Chat

# Shortcuts settings, command name: open Settings.
settings-m-shortcuts-label-open-settings = Open Settings

# Shortcuts settings, command name: search across all Tasks.
settings-m-shortcuts-label-search-tasks = Search every Task

# Shortcuts settings, command name: go to the previous Task in the sidebar.
settings-m-shortcuts-label-previous-task = Previous Task

# Shortcuts settings, command name: go to the next Task in the sidebar.
settings-m-shortcuts-label-next-task = Next Task

# Shortcuts settings, command name: scroll to the message the user wrote before.
settings-m-shortcuts-label-previous-prompt = Previous Prompt

# Shortcuts settings, command name: scroll to the message the user wrote after.
settings-m-shortcuts-label-next-prompt = Next Prompt

# Shortcuts settings, command name: toggle the sidebar.
settings-m-shortcuts-label-toggle-sidebar = Show or hide the sidebar

# Shortcuts settings, command name: toggle the Outputs panel.
settings-m-shortcuts-label-toggle-outputs = Show or hide Outputs

# Shortcuts settings, command name on macOS: the app stays in the menu bar, so this closes windows only.
settings-m-shortcuts-label-close-all-windows = Close all windows

# Shortcuts settings, command name on Linux: quit the app.
settings-m-shortcuts-label-quit = Quit

# Shortcuts settings, line under the search command.
settings-m-shortcuts-description-search-tasks = Puts the cursor in the sidebar's search box.

# Shortcuts settings, line under the previous and next prompt commands.
settings-m-shortcuts-description-prompt-jump = Scrolls the open Task to the message you wrote before or after.

# Shortcuts settings, line under the close-all-windows command on macOS.
settings-m-shortcuts-description-quit-mac = Concierge keeps running in the menu bar. Quit it from the menu-bar icon.

# Shortcuts settings, line under the quit command on Linux.
settings-m-shortcuts-description-quit = Works from any Concierge window.

# Shortcuts settings, warning under a command whose keystroke another command has. { $command } is that command's name.
settings-m-shortcuts-clash-command = Also the shortcut for { $command }

# Shortcuts settings, warning under a command whose keystroke text fields act on.
settings-m-shortcuts-clash-text-fields = Text fields use this key

# Send key setting, detail under the Enter option on Linux.
settings-m-shortcuts-detail-enter-linux = Shift+Enter adds a new line.

# Send key setting, detail under the Enter option on macOS. ⇧ is the Shift key glyph.
settings-m-shortcuts-detail-enter-mac = ⇧Enter adds a new line.

# Send key setting, detail under the Ctrl+Enter (⌘Enter on macOS) option.
settings-m-shortcuts-detail-ctrl-enter = Enter adds a new line.

# Composer hint. { $keys } is the key that sends, such as Enter or Ctrl+Enter.
settings-m-shortcuts-hint-send = { $keys } to send

# Quick panel hint under an answer. { $keys } is the key that sends.
settings-m-shortcuts-hint-quick-panel = { $keys } asks · Esc closes

# Skills section, text under the section title. Scratch is a Task's own folder.
settings-m-skills-intro = Skills are instructions every agent loads when the job fits. They sync to your other Machines. Below Full access, a Task leaves new Skills in its Scratch for you to add.

# Skills section, line under the Concierge Skills title.
settings-m-skills-concierge-line = New Tasks get the ones that are on, next to each agent's own.

# Skills section, shown when the list of Concierge Skills is empty.
settings-m-skills-none-yet = No Concierge Skills yet. Add one and every agent can use it.

# Skills section, line under the agents' own skills title.
settings-m-skills-harnesses-line = Kept by the agents themselves, so Concierge only lists them. Add or remove them in the agent.

# Skills section, shown when an agent's list holds none.
settings-m-skills-no-own = No skills of its own yet.

# Delete dialog title. { $name } is the Skill's name.
settings-m-skills-delete-title = Delete “{ $name }”?

# Delete dialog text under the title.
settings-m-skills-delete-note = New Tasks stop getting it, on every Machine of your Account. This can't be undone.

# Count of an agent's own skills, next to its name.
settings-m-skills-counted = { $count ->
    [0] No skills
    [one] { $count } skill
   *[other] { $count } skills
}

# Where an agent keeps its skills, one folder. { $directory } is a path in backticks, drawn as code.
settings-m-skills-looks-in-one = Looks in { $directory }.

# Where an agent keeps its skills, several folders. { $first } is a comma-separated list of paths in backticks, { $last } the final one.
settings-m-skills-looks-in-many = Looks in { $first } and { $last }.

# Skill editor title for a new Skill.
settings-m-skills-new-title = New Skill

# Skill editor title for an existing Skill. { $name } is the Skill's name.
settings-m-skills-edit-title = Edit { $name }

# Where on macOS the user turns Concierge back on after turning it off. Match the wording of the system's own Settings app.
settings-m-open-at-login-login-items = System Settings › General › Login Items & Extensions

# Open at login row where a Nix configuration decides.
settings-m-open-at-login-managed-by-nix = Managed by your Nix configuration.

# Open at login row when the user turned the Mac app off in System Settings. { $where } is the System Settings path.
settings-m-open-at-login-system-settings = Concierge is turned off in { $where }. Turn it back on there.

# Open at login row on Linux where home-manager decides. { $option } is a home-manager option name.
settings-m-open-at-login-nix-linux = Change it with `{ $option }`.

# Open at login row on macOS where a Nix configuration decides.
settings-m-open-at-login-nix-mac = Change it where your Nix configuration starts Concierge.

# Open at login row when the AppImage leaves the autostart entry to another installation.
settings-m-open-at-login-other-installation = Concierge is also installed another way here, such as with home-manager, and the AppImage leaves that installation alone. Change it where that installation is set up.

# Open at login row on Linux for a build that is neither the AppImage nor started by Nix.
settings-m-open-at-login-nothing-linux = Only the AppImage or Concierge from Nix opens at login. This build is neither.

# Open at login row on macOS for a binary run outside its app bundle.
settings-m-open-at-login-nothing-mac = Only Concierge.app in Applications opens at login. This build runs outside the app bundle.

# Recovery key field, while it is empty. Shows the shape of the key; keep the groups of four.
settings-m-keys-placeholder = XXXX-XXXX-XXXX-…

# Recovery key row while signing in to an Account that exists already.
settings-m-keys-sign-in-key-line = Everything in the Account is encrypted with it. Without it, this Machine signs in but syncs nothing.

# Row that unlocks an Account. The key is 32 letters and digits.
settings-m-keys-unlock-line = 32 letters and digits, as you wrote it down.

# Fingerprint row in Settings. Collaborators are the people a Task is shared with.
settings-m-keys-fingerprint-line = What Collaborators see for you. If theirs differs, share nothing until it matches.

# Recovery key row of an Account that can make a new key.
settings-m-keys-recovery-row-line = Opens this Account on a new Machine.

# Dialog title before a new Recovery key replaces the old one.
settings-m-keys-new-key-title = Make a new Recovery key?

# Dialog note under the new-key question.
settings-m-keys-new-key-note = The Recovery key you have now stops working. A new Machine can then read the Account only with the new key. Machines signed in already keep syncing.

# Title of the screen that shows a Recovery key made with the Account.
settings-m-keys-save-title = Save your Recovery key

# Title of the screen that shows a Recovery key that replaced another.
settings-m-keys-save-new-title = Save your new Recovery key

# Line on the Recovery key screen saying what the key is for.
settings-m-keys-save-line = A new Machine needs this key to read anything in the Account. Keep it in a password manager or write it down. This is the only time it's shown.

# Line on the Recovery key screen saying the old key no longer works.
settings-m-keys-old-key-gone = The old Recovery key no longer works.

# Warning on the Recovery key screen about losing the key.
settings-m-keys-loss-warning = If you lose this key and every Machine signed in to the Account, the data is gone for good. Nobody can recover it, the server's operator included.

# Checkbox label that has to be ticked before the Recovery key screen closes.
settings-m-keys-kept-label = I've stored it somewhere safe

# Line above the fingerprints in a shared Task's Collaborator list.
settings-m-keys-compare-line = Compare each fingerprint with that person outside Concierge. If they don't match, a key may have been swapped: share nothing until they do.

# Warning under a Collaborator whose key changed after they were invited.
settings-m-keys-changed-since-invited = Their key changed since they were invited. Check this fingerprint with them before you share more.

# Warning under the Task's starter whose key changed after the Collaborator joined.
settings-m-keys-changed-since-joined = Their key changed since you joined. Check this fingerprint with them before you share more.

# Line under the Recovery key screen's title. { $email } is the Account's email, { $host } the server.
settings-m-keys-for-line = For `{ $email }` on `{ $host }`.

# Defaults for new Tasks, error line when a change failed. { $error } is the daemon's reason.
settings-m-defaults-change-failed = Couldn't change the defaults. Try again. ({ $error })

# Network settings, error line when a change to the hosts failed. { $error } is the daemon's reason.
settings-m-network-change-failed = Couldn't change the hosts. Try again. ({ $error })

# Skills section, error line when turning a Skill on or off failed. { $error } is the daemon's reason.
settings-m-skills-toggle-failed = Couldn't turn the Skill on or off. Try again. ({ $error })

# Skills section, error line when deleting a Skill failed. { $error } is the daemon's reason.
settings-m-skills-delete-failed = Couldn't delete the Skill. Try again. ({ $error })

# Skills section, error line when reading a Skill failed. { $error } is the daemon's reason.
settings-m-skills-read-failed = Couldn't read the Skill. ({ $error })

# Storage settings, error line when removing a Task from the Sync server failed. { $error } is the reason.
settings-m-storage-remove-failed = Couldn't remove it from the server. Try again. ({ $error })

# Storage settings, error line when moving files to the trash failed. { $error } is the reason.
settings-m-storage-trash-failed = Couldn't move them to the trash. Try again. ({ $error })

# Storage settings, error line when moving deleted Tasks' files to the trash failed. { $error } is the reason.
settings-m-storage-bulk-trash-failed = Couldn't move their files to the trash. ({ $error })

# Open at login row, error line when changing the setting failed. { $error } is the reason.
settings-m-open-at-login-change-failed = Couldn't change whether Concierge opens at login. Try again. ({ $error })

# Open at login row, error line when reading what starts at login failed. { $error } is the reason.
settings-m-open-at-login-read-failed = Couldn't read what starts at login. ({ $error })

## Settings panes: General, Hotkeys, Network, Storage, Skills, About, Defaults, Ensemblr Bridge, Connectors, and the parts they share.

# General pane, the Open at login row's description.
settings-general-open-at-login-description = Start Concierge when you log in.

# General pane, under the Startup heading (macOS).
settings-general-startup-line-macos = Concierge starts in the menu bar when you log in, with no window open. Automations run at login either way.

# General pane, under the Startup heading (Linux).
settings-general-startup-line-other = Concierge starts in the tray when you log in, with no window open. Automations run at login either way.

# General pane, shown while the system hasn't answered yet.
settings-general-checking = Checking what starts at login…

# General pane, the locked value when a Nix configuration turns Open at login on; keep it short.
settings-general-on = On

# General pane, the locked value when a Nix configuration turns Open at login off; keep it short.
settings-general-off = Off

# General pane, the label of the Open at login row.
settings-general-open-at-login = Open at login

# General pane, button that reads the login list again after a failure.
settings-general-try-again = Try again

# General pane, the section heading.
settings-general-startup = Startup

# Settings panes, button that loads a pane again after a failure.
settings-parts-try-again = Try again

# Settings panes, the failure line: what failed, then why. $what is the pane's own sentence, $reason the daemon's words.
settings-parts-failed-with-reason = { $what }: { $reason }

# About pane, under the name. { $version } is the version number.
settings-about-version = Version { $version }

# About pane, row label for the build.
settings-about-build = Build

# About pane, row label for how Concierge was installed.
settings-about-installed = Installed

# About pane, row label for who made Concierge.
settings-about-creator = Creator

# About pane, row label for the application id.
settings-about-app-id = App id

# About pane, row label for the background service.
settings-about-background-service = Background service

# About pane, row label for the license.
settings-about-license = License

# About pane, row label for the Rust crates' licenses.
settings-about-rust-crates = Rust crates

# About pane, heading of the open source software section.
settings-about-open-source = Open source software

# About pane, button that copies the version info; keep it short.
settings-about-copy-version = Copy version info

# About pane, shown beside the Copy button for a moment after copying.
settings-about-copied = Copied

# About pane, tooltip of the Quit button. { $keys } is the shortcut.
settings-about-quit-tooltip = Quit Concierge ({ $keys })

# About pane, button that quits the app; keep it short.
settings-about-quit = Quit Concierge

# Connectors pane, heading of the section with the default for every Task.
settings-connectors-default-title = Default for every Task

# Connectors pane, shown when reading the Connectors failed, before the reason.
settings-connectors-waiting-failed = Couldn't read the Connectors

# Connectors pane, shown while the Connectors load.
settings-connectors-waiting-loading = Reading the Connectors…

# Connectors pane, button that shows or hides how a Connector starts and its tools' own names.
settings-connectors-technical = Technical details

# Connectors pane, shown under an open Connector that listed no tools.
settings-connectors-no-tools = It offered no tools the last time it connected.

# Connectors pane, in an opened Connector that isn't connected and has no known tools.
settings-connectors-tools-once-connected = Its tools show once it connects.

# Connectors pane, button that shows or hides a Connector's tools. { $count } is how many.
settings-connectors-tools-count = Tools · { $count }

# Ensemblr Bridge pane, the line under the default section's heading.
settings-ensemblr-default-line = What every Task gets, unless its Project or the Task changes it. A Task also needs a Linked Ensemblr Project: link one in a Project's Ensemblr tab, or with the Bridge button in the composer.

# Ensemblr Bridge pane, the line under the Messages heading.
settings-ensemblr-messages-line = Ensemblr's agents can write to a Task here.

# Ensemblr Bridge pane, heading of the section that says how Ensemblr is.
settings-ensemblr-status = Status

# Ensemblr Bridge pane, heading of the section with the default for every Task.
settings-ensemblr-default-title = Default for every Task

# Ensemblr Bridge pane, heading of the section that picks the Task that takes Ensemblr's agents' messages.
settings-ensemblr-messages = Messages

# Defaults pane, shown when reading the defaults failed, before the reason.
settings-defaults-waiting-failed = Couldn't read the defaults

# Defaults pane, shown while the defaults load.
settings-defaults-waiting-loading = Reading the defaults…

# Defaults pane, the Harness row's description.
settings-defaults-harness-line = The agent a new Task starts on. A Task can switch until its first message.

# Defaults pane, under the model section's heading.
settings-defaults-model-line = What a new Claude Code Task runs on, and how long it thinks before it answers. Tasks on other agents start on their own defaults. A model that doesn't offer the chosen thinking level uses its closest one.

# Defaults pane, heading of the Access level section.
settings-defaults-access-title = Access level

# Defaults pane, under the Access level heading.
settings-defaults-access-line = How far a new Task can reach.

# Defaults pane, heading of the Approval mode section.
settings-defaults-approval-title = Approval mode

# Defaults pane, under the Approval mode heading. Ask, Auto and Never ask are the mode names.
settings-defaults-approval-line = Whether a new Task asks before it acts. In Ask and Auto, anything outside the Access level asks; in Never ask it's refused.

# Defaults pane, heading of the Grants section.
settings-defaults-grants-title = Grants

# Defaults pane, under the Grants heading.
settings-defaults-grants-line = What a new Task can reach past its Access level.

# Defaults pane, the Model row's description when the chosen model has none.
settings-defaults-model-fallback = The model a new Task starts on.

# Defaults pane, label of the Model row.
settings-defaults-model = Model

# Defaults pane, title of the section on the Subagents a Task's agent starts.
settings-defaults-agents-title = Subagents

# Defaults pane, under that title.
settings-defaults-agents-line = Agents that a Task's agent starts to share the work. A change reaches every Task on this computer from its next turn.

# Defaults pane, label of the switch that lets a Task's agent start Subagents on other agents than its own, such as Codex from Claude Code.
settings-defaults-cross-harness = Cross-Harness orchestration

# Defaults pane, that switch's description.
settings-defaults-cross-harness-line = A Task's agent can start Subagents on any agent installed here. Off, it can start them only on its own.

# Defaults pane, label of the switch for the Subagents an agent has itself. `{ $harness }` is its name, such as Codex.
settings-defaults-native-subagents = { $harness }'s own Subagents

# Defaults pane, that switch's description.
settings-defaults-native-subagents-line = { $harness } can start Subagents with its own tools too. Off, it starts them only through Concierge.

# Defaults pane, label of the row for Muse Code's Contributor mode, a setting of Muse Code's own.
settings-defaults-contributor = Contributor mode

# Defaults pane, the Contributor mode row's description.
settings-defaults-contributor-line = On a Muse subscription, Meta may train its models on your prompts, code and answers. You get more usage in return.

# Defaults pane, Contributor mode: the choice that follows Muse Code's own setting.
settings-defaults-contributor-as-in-muse = As set in Muse Code

# Under that choice in the menu. /settings is a command in Muse Code; keep it.
settings-defaults-contributor-as-in-muse-line = Follows the setting in Muse's own /settings.

# Defaults pane, Contributor mode: the choice that turns it off for every Muse Code Task.
settings-defaults-contributor-off = Off

# Under that choice in the menu.
settings-defaults-contributor-off-line = Meta doesn't train on what your Tasks send. Applies when a Task next starts.

# Defaults pane, heading of the model and thinking level section.
settings-defaults-model-title = Model and thinking level

# Defaults pane, label of the Harness row.
settings-defaults-harness = Harness

# Defaults pane, label of the Thinking level row.
settings-defaults-thinking = Thinking level

# Defaults pane, label of the switch that makes a Task's last level or mode the default.
settings-defaults-follow = Follow my last choice

# Hotkeys pane, the recorder's button text while it waits for the new keys; keep it short, it sits in a button.
settings-hotkeys-recording = Press the new shortcut · Esc cancels

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Linux keyboards.
settings-hotkeys-needs-modifier-linux = Hold Ctrl, Alt or Super with the key, or use an F key.

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Mac keyboards.
settings-hotkeys-needs-modifier-mac = Hold Control, Option or Command with the key, or use an F key.

# Hotkeys pane, what an unbound global shortcut shows; keep it short.
settings-hotkeys-not-set = Not set

# Hotkeys pane, under a global shortcut whose keys change only in the desktop's settings.
settings-hotkeys-change-in-desktop = Change it in your desktop's keyboard settings.

# Hotkeys pane, macOS: under a global shortcut that couldn't be registered.
settings-hotkeys-keys-taken = Another app already uses these keys. The Quick panel still opens from the menu-bar icon.

# Hotkeys pane, macOS: under a shortcut other than the Quick panel's that couldn't be registered.
settings-hotkeys-keys-taken-other = Another app already uses these keys.

# Hotkeys pane, heading of the global shortcuts section.
settings-hotkeys-global-title = Global shortcuts

# Hotkeys pane, under the global shortcuts heading.
settings-hotkeys-global-line = Your desktop owns these keys. They work from any app while Concierge runs.

# Hotkeys pane, macOS: under the global shortcuts heading.
settings-hotkeys-global-line-mac = Concierge sets these keys. They work from any app while it runs.

# Hotkeys pane, heading of the section that picks the key that sends a message.
settings-hotkeys-send-title = Send messages with

# Hotkeys pane, under the Send messages with heading.
settings-hotkeys-send-line = In the Main window and in the Quick panel.

# Hotkeys pane, button that resets every in-app shortcut.
settings-hotkeys-reset-all = Reset all to defaults

# Hotkeys pane, heading of the in-app shortcuts section.
settings-hotkeys-in-app-title = In-app shortcuts

# Hotkeys pane, under the in-app shortcuts heading.
settings-hotkeys-in-app-line = Click a shortcut, or press Enter on it, then press the new keys.

# Hotkeys pane, tooltip of a shortcut's keys button. { $command } is the command's name.
settings-hotkeys-change-for = Change the shortcut for { $command }

# Hotkeys pane, tooltip of the button that resets one shortcut. { $keys } are its default keys.
settings-hotkeys-back-to = Back to { $keys }

# Hotkeys pane, shown while the global shortcuts are being set up.
settings-hotkeys-setting-up = Setting up…

# Hotkeys pane, button that opens the desktop's shortcut settings; keep it short.
settings-hotkeys-change = Change…

# Hotkeys pane, warning when the desktop's shortcut settings couldn't be opened. { $failure } is the reason.
settings-hotkeys-settings-failed = Couldn't open your desktop's shortcut settings. ({ $failure })

# Hotkeys pane, the value of a global shortcut that is turned off; keep it short.
settings-hotkeys-off = Off

# Hotkeys pane, under a turned-off global shortcut. { $switch } is an environment variable name.
settings-hotkeys-turned-off = Turned off by { $switch }.

# Hotkeys pane, above the command to bind by hand.
settings-hotkeys-bind-by-hand = Bind this command to a key in your desktop's settings:

# Network pane, button that adds a refused host to the allowed hosts; keep it short.
settings-network-add = Add

# Network pane, button that hides the refused hosts; keep it short.
settings-network-dismiss = Dismiss

# Network pane, heading of the section that lists hosts a Task's proxy refused.
settings-network-refused-title = Refused by a Task

# Network pane, shown in an empty host list the user can add to.
settings-network-none-yet = None yet.

# Network pane, shown in an empty host list the user can't change.
settings-network-none = None.

# Network pane, heading of the section with the hosts the user allows.
settings-network-your-hosts-title = Your hosts

# Network pane, heading of the section with the hosts each Connector may reach.
settings-network-connectors-title = Connectors

# Network pane, row label for the hosts every level may reach.
settings-network-every-level = Every level

# Network pane, row label for the hosts Folder access adds.
settings-network-folder-access-adds = Folder access adds

# Network pane, heading of the section with the hosts that are always allowed.
settings-network-built-in-title = Built in

# Network pane, row label for the path of the settings file.
settings-network-file = File

# Network pane, row label for the path a settings file link points to.
settings-network-links-to = Links to

# Network pane, button that opens the settings file; keep it short.
settings-network-open-settings-file = Open settings file

# Network pane, note under the lists. { $path } is where the list is kept; the backticks show it in the code font.
settings-network-kept-in = Concierge keeps this list in `{ $path }`.

# Network pane, button that reads the network settings again; keep it short.
settings-network-try-again = Try again

# Network pane, shown when the settings couldn't be read. { $failure } is the reason.
settings-network-load-failed = Couldn't read the network settings. Try again. ({ $failure })

# Network pane, shown while the network settings load.
settings-network-loading = Reading the network settings…

# Network pane, tooltip of the button that takes a host out of a list.
settings-network-remove = Remove

# Network pane, label before the paths a Connector may read; keep it short, it has a fixed width.
settings-network-reads = Reads

# Network pane, label before the paths a Connector may write; keep it short, it has a fixed width.
settings-network-writes = Writes

# Network pane, Pictures section, the switch row's description.
settings-network-pictures-load-line = Show the pictures an answer links to. Concierge fetches each one once, over a secure connection and without cookies, and keeps it with its Task. While this is off, each picture waits for you to choose Load image.

# Network pane, Pictures section, under its heading.
settings-network-pictures-line = Pictures in answers come from your Folders, a Task's files and the web.

# Network pane, Pictures section, label of the switch row.
settings-network-pictures-load = Load images from the web

# Network pane, heading of the Pictures section.
settings-network-pictures-title = Pictures

# Skills pane, shown when listing the Skills failed, before the reason.
settings-skills-waiting-failed = Couldn't list the Skills

# Skills pane, shown while the Skills load.
settings-skills-waiting-loading = Reading the Skills…

# Skills pane, button that starts a new Skill; keep it short.
settings-skills-new = New Skill

# Skills pane, heading of the section with the Skills every agent gets.
settings-skills-concierge-title = Concierge Skills

# Skills pane, heading of the section with the skills each installed agent keeps itself.
settings-skills-harnesses-title = Each agent's own skills

# Skills pane, button that hides a refusal message; keep it short.
settings-skills-dismiss = Dismiss

# Skills pane, under a Skill's description when the Machine has several Accounts. { $account } is the Account's name.
settings-skills-in-account = In { $account }

# Skills pane, tooltip of the button that moves a Skill to another Account.
settings-skills-move = Move to Account…

# Skills pane, tooltip of the button that edits a Skill.
settings-skills-edit = Edit

# Skills pane, tooltip of the button that deletes a Skill. The dots mean a question follows.
settings-skills-delete = Delete…

# Skills pane, the editor's line under its title. name: and description: are the SKILL.md front matter keys, which stay as they are.
settings-skills-editor-line = The whole SKILL.md. The name: in the front matter names the Skill, and description: says when an agent should use it.

# Skills pane, the editor's label before the Account picker.
settings-skills-account = Account

# Skills pane, editor button that saves the Skill; keep it short.
settings-skills-save = Save

# Skills pane, editor button that closes the editor without saving; keep it short.
settings-skills-cancel = Cancel

# Skills pane, the confirm button of the dialog that deletes a Skill; keep it short.
settings-skills-delete-confirm = Delete

# Storage pane, shown when measuring failed, before the reason.
settings-storage-waiting-failed = Couldn't measure what Concierge keeps on disk

# Storage pane, shown while the daemon measures.
settings-storage-waiting-loading = Measuring what Concierge keeps on disk…

# Storage pane, label of the measure-again button while it measures; keep it short.
settings-storage-measuring = Measuring…

# Storage pane, label of the button that measures again; keep it short.
settings-storage-refresh = Refresh

# Storage pane, button that hides the notices after a move to the trash; keep it short.
settings-storage-dismiss = Dismiss

# Storage pane, warning heading over the files the daemon kept. { $what } is a count with its noun, such as "2 files".
settings-storage-stayed = { $what } stayed where it was:

# Storage pane, the cleanup row's description when no deleted Task has files left.
settings-storage-nothing-to-clean = Nothing to clean up.

# Storage pane, button that opens the question about cleaning up deleted Tasks; keep it short.
settings-storage-clean-up = Clean up…

# Storage pane, label of the cleanup row.
settings-storage-deleted-files = Deleted Tasks' files

# Storage pane, heading of the cleanup section.
settings-storage-cleanup-title = Clean up deleted Tasks

# Storage pane, button that opens the question about removing every orphan; keep it short.
settings-storage-remove-all = Remove all…

# Storage pane, title of the question about removing every orphan.
settings-storage-remove-orphans-title = Remove all orphans?

# Storage pane, heading of the orphans section.
settings-storage-orphans-title = Orphans

# Storage pane, heading of the speech models section.
settings-storage-speech-title = Speech models

# Storage pane, title of the question about cleaning up deleted Tasks.
settings-storage-cleanup-question = Clean up deleted Tasks?

# Storage pane, tooltip of the button that opens a file or folder.
settings-storage-open = Open

# Storage pane, tooltip of the button that shows a file or folder in the file manager.
settings-storage-show = Show in file manager

# Storage pane, tooltip of the button that moves a file or folder to the trash.
settings-storage-move-to-trash = Move to trash

# Storage pane, title of the question before moving one file or folder to the trash. { $name } is its name.
settings-storage-move-question = Move “{ $name }” to the trash?

# Storage pane, button that opens the question about deleting the picked Tasks; keep it short.
settings-storage-delete = Delete…

# Storage pane, heading of the totals section.
settings-storage-on-disk = On disk

# Storage pane, small text after the total size, as in "1.2 GB in total".
settings-storage-in-total = in total

# Storage pane, the confirm button of the question about moving files to the trash; keep it short.
settings-storage-confirm-trash = Move to trash

# Storage pane, the confirm button of the question about deleting the picked Tasks; keep it short.
settings-storage-confirm-delete = Delete

# Storage pane, beside a Task in the delete question when the Task is already deleted.
settings-storage-deleted-already = Deleted already

# Storage pane, under the list in the trash questions. { $summary } is a count and a size, such as "3 items, 2.1 MB".
settings-storage-total = Total: { $summary }

# Storage pane, shown in the Tasks list when the filters match no Task.
settings-storage-no-match = No Tasks match.

# Storage pane, shown in the Tasks list when the Tasks that remain keep no files.
settings-storage-no-files = No Tasks keep anything on disk.

# Storage pane, shown in the Tasks list when there are no Tasks.
settings-storage-no-tasks = No Tasks yet.

# Storage pane, heading of the Tasks section.
settings-storage-tasks-title = Tasks

# Storage pane, label before the sort buttons.
settings-storage-sort-by = Sort by

# Storage pane, button on a deleted Task that removes it from the Sync server.
settings-storage-remove-from-server = Remove from the server

# Storage pane, the confirm button of the question about removing a Task from the Sync server; keep it short.
settings-storage-remove = Remove

# Storage pane, small mark beside a deleted Task's title; keep it short.
settings-storage-deleted = Deleted

# Storage pane, shown under an open Task that keeps no files.
settings-storage-nothing-on-disk = Nothing on disk.

# Settings, the line under the Ensemblr Bridge page's title.
settings-view-ensemblr-intro = Lets Tasks here start and steer agents in Ensemblr, and lets those agents write back.

# Settings, tooltip of the Back button in the narrow header. (Esc) is the key that does the same.
settings-view-back-tip = Back (Esc)

# Settings, the word before the section's name in the narrow header; keep it short.
settings-view-title = Settings

# Settings, the Back button at the top of the section list; keep it short.
settings-view-back = Back

## Settings, General pane: the Language section (ADR 0212).

# General pane, heading of the Language section.
settings-language-title = Language

# General pane, the label of the row that picks the language.
settings-language-row = Language

# General pane, the line under the Language row's label.
settings-language-description = The language Concierge shows its words in.

# General pane, first choice of the language picker: follow the computer's language. Other choices are language names in their own language and are not translated.
settings-language-system = Match system

# General pane, heading of the dictation section.
settings-dictation-title = Dictation

# General pane, label of the row that picks the speech model dictation uses.
settings-dictation-model = Speech model
