## The app shell: the tray icon, and the notices the app raises when a request fails.

# The tray menu's first item: brings the Main window forward.
app-tray-open = Open Concierge
# The tray menu's item that opens the Quick panel.
app-tray-quick-panel = Quick panel
# The tray menu's item that starts a new Chat.
app-tray-new-chat = New Chat
# The tray menu's item that opens Settings.
app-tray-settings = Settings…
# The tray menu's last item: the only way to end the app (it keeps running with its windows closed).
app-tray-quit = Quit
# The tray icon's tooltip while Tasks wait for the user to allow something or answer.
app-tray-waiting = { $count ->
    [one] A Task needs you
   *[other] { $count } Tasks need you
}

# The error notice or empty-state line when a request has no daemon to go to.
app-cant-reach-concierge-in-the-background = Can't reach Concierge in the background.

# The notice when a Task is started while another is still being started.
app-concierge-is-already-starting-a-task = Concierge is already starting a Task.

# The start of a failure notice: starting a new Chat failed. A reason follows it.
app-couldnt-start-a-chat = Couldn't start a Chat

# The start of a failure notice: starting a Cowork task failed. A reason follows it.
app-couldnt-start-a-cowork-task = Couldn't start a Cowork task

# The start of a failure notice: starting a Task in a Project failed. A reason follows it.
app-couldnt-start-a-task = Couldn't start a Task

# A failure notice: what failed (a sentence without its full stop, one of the "Couldn't ..." messages), then the reason from the daemon.
app-failed-try-again = { $failure }. Try again. ({ $error })

# The start of a failure notice: saving an Automation failed. A reason follows it.
app-couldnt-save-the-automation = Couldn't save the Automation

# The start of a failure notice: turning an Automation on failed. A reason follows it.
app-couldnt-enable-the-automation = Couldn't enable the Automation

# The start of a failure notice: turning an Automation off failed. A reason follows it.
app-couldnt-disable-the-automation = Couldn't disable the Automation

# The start of a failure notice: renaming an Automation failed. A reason follows it.
app-couldnt-rename-the-automation = Couldn't rename the Automation

# The start of a failure notice: moving an Automation failed. A reason follows it.
app-couldnt-move-the-automation = Couldn't move the Automation

# The start of a failure notice: deleting an Automation failed. A reason follows it.
app-couldnt-delete-the-automation = Couldn't delete the Automation

# The start of a failure notice: starting a Run of an Automation failed. A reason follows it.
app-couldnt-start-a-run = Couldn't start a Run

# The start of a failure notice: making a new secret for an Automation's trigger failed. A reason follows it.
app-couldnt-make-a-new-secret = Couldn't make a new secret

# The notice when the Task's Project is gone from the daemon, so its folder can't be opened.
app-this-task-isnt-in-a-project-any = This Task isn't in a Project any more.

# The start of a failure notice: opening a folder in the file manager failed. A reason follows it.
app-couldnt-open-the-file-manager = Couldn't open the file manager

# The start of a failure notice: opening a file failed. A reason follows it.
app-couldnt-open-the-file = Couldn't open the file

# The start of a failure notice: showing a file in its folder failed. A reason follows it.
app-couldnt-show-the-file-in-its-folder = Couldn't show the file in its folder

# The notice when a file the user asked to open is gone. `name` is its file name.
app-file-gone = { $name } is no longer on disk. It may have moved or been deleted.

# What the picker says about a Share for a Task the daemon doesn't have. `task` is its id.
app-no-such-task = Concierge has no Task { $task }; pick another.

# The reason shown when Settings can't open the global shortcuts' settings because the shortcut service isn't running. Lowercase: it follows a lead-in.
app-global-shortcuts-not-running = the global shortcuts aren't running

# The start of a failure notice: restarting the daemon's service failed. A reason follows it.
app-couldnt-restart-the-service = Couldn't restart the service

# The notice when a file chosen as a Skill couldn't be added. `name` is its file name, `reason` why.
app-couldnt-add-skill = Couldn't add { $name } to the Skills. ({ $reason })

# Why a chosen file isn't added as a Skill. Lowercase: it follows a lead-in.
app-skill-too-big = it's too big to be a Skill

# The start of a failure notice: renaming a Task failed. A reason follows it.
app-couldnt-rename-the-task = Couldn't rename the Task

# The start of a failure notice: pinning a Task failed. A reason follows it.
app-couldnt-pin-the-task = Couldn't pin the Task

# The start of a failure notice: unpinning a Task failed. A reason follows it.
app-couldnt-unpin-the-task = Couldn't unpin the Task

# The start of a failure notice: moving a Task failed. A reason follows it.
app-couldnt-move-the-task = Couldn't move the Task

# The start of a failure notice: deleting a Task failed. A reason follows it.
app-couldnt-delete-the-task = Couldn't delete the Task

# The start of a failure notice: creating a Project failed. A reason follows it.
app-couldnt-create-the-project = Couldn't create the Project

# The start of a failure notice: renaming a Project failed. A reason follows it.
app-couldnt-rename-the-project = Couldn't rename the Project

# The start of a failure notice: deleting a Project failed. A reason follows it.
app-couldnt-delete-the-project = Couldn't delete the Project

# The start of a failure notice: moving a Project failed. A reason follows it.
app-couldnt-move-the-project = Couldn't move the Project

# The start of a failure notice: attaching a Folder to a Project failed. A reason follows it.
app-couldnt-attach-the-folder = Couldn't attach the Folder

# The start of a failure notice: detaching a Folder from a Project failed. A reason follows it.
app-couldnt-detach-the-folder = Couldn't detach the Folder

# The start of a failure notice: mapping a Folder to a place on this computer failed. A reason follows it.
app-couldnt-map-the-folder = Couldn't map the Folder

# The start of a failure notice: forgetting where a Folder is on this computer failed. A reason follows it.
app-couldnt-forget-where-the-folder-is = Couldn't forget where the Folder is

# The start of a failure notice: opening a Project's Instructions failed. A reason follows it.
app-couldnt-open-the-instructions = Couldn't open the Instructions

# The notice when something is asked of Concierge before its setup is finished.
app-concierge-isnt-set-up-yet-finish-on = Concierge isn't set up yet. Finish on the setup screen first.

# The start of a failure notice: starting the install of Claude Code failed. A reason follows it.
app-couldnt-start-installing = Couldn't start installing

# The start of a failure notice: stopping the install of Claude Code failed. A reason follows it.
app-couldnt-stop-installing = Couldn't stop installing

# The start of a failure notice: starting Claude's sign-in failed. A reason follows it.
app-couldnt-start-signing-in = Couldn't start signing in

# The start of a failure notice: cancelling Claude's sign-in failed. A reason follows it.
app-couldnt-cancel-signing-in = Couldn't cancel signing in

# The name of the global shortcut that opens or closes the Quick panel, in the desktop's own shortcut settings.
app-open-or-close-the-concierge-quick-panel = Open or close the Concierge Quick panel

# The name of the global shortcut that sends the copied text to Concierge (macOS), in the desktop's shortcut settings.
app-send-copied-text-to-concierge = Send copied text to Concierge

# The name of the global shortcut that sends the selected text to Concierge (Linux), in the desktop's shortcut settings.
app-send-selection-to-concierge = Send selection to Concierge

# Why the daemon can't start: the app's code signature was refused. Shown in Settings after a lead-in.
app-bad-signature = macOS doesn't accept this copy's signature; reinstall Concierge

# A refusal from macOS's background-service manager. `said` is the system's description, `code` its error code to look up.
app-service-error = { $said } (SMAppService error { $code })

# Why the daemon can't start from an app without its launch agent. Shown in Settings after a lead-in.
app-missing-part = this copy of Concierge is missing a part; reinstall it

# Why the daemon doesn't start while the user has its launch agent turned off. `where` names the macOS settings page.
app-agent-turned-off = Concierge isn't allowed to run in the background; turn it on in { $where }

# Shown when a pasted picture can't be kept (Linux). The two names are environment variables and stay as written.
app-nowhere-for-pictures-linux = Neither XDG_CACHE_HOME nor HOME is set, so there's nowhere to keep a pasted picture.

# Shown when a pasted picture can't be kept (macOS). HOME is an environment variable and stays as written.
app-nowhere-for-pictures-macos = HOME isn't set, so there's nowhere to keep a pasted picture.

# Shown when a picture can't be copied because the desktop has no clipboard Concierge can reach.
app-no-clipboard = There's no clipboard to copy the picture to: the desktop offers neither Wayland data control nor X11.

# What the Automation form says once a save went through.
app-saved = Saved.

# What the Automation form says once Run now started a Run on this computer.
app-started-a-run-it-shows-under-runs = Started a Run. It shows under Runs.

# What the Automation form says once its trigger's secret was replaced.
app-made-a-new-secret-the-old-one = Made a new secret. The old one no longer works.

# What the Automation editor says when there is nowhere to write the prompt file.
app-concierge-cant-find-your-cache-directory-so = Concierge can't find your cache directory, so it can't open the prompt in your editor.

# The start of a failure notice: opening an Automation's prompt in the user's editor failed. A reason follows it.
app-couldnt-open-the-prompt-in-your-editor = Couldn't open the prompt in your editor

# What the Automation editor says once it took in a save from the user's editor.
app-took-in-the-prompt-you-saved-in = Took in the prompt you saved in your editor. Save keeps it.

# The start of a failure notice: the prompt the user saved in their editor couldn't be read. A reason follows it.
app-couldnt-read-the-prompt-you-saved = Couldn't read the prompt you saved in your editor

# The notice when the composer's @ file search failed. `error` says why.
app-couldnt-look-for-files = Couldn't look for files. ({ $error })

# The start of a failure notice: sending the user's answer to a Computer use request failed. A reason follows it.
app-couldnt-send-your-answer = Couldn't send your answer

# The start of a failure notice: stopping a Computer use session failed. A reason follows it.
app-couldnt-stop-computer-use = Couldn't stop Computer use

# The start of a failure notice: starting a Computer use session failed. A reason follows it.
app-couldnt-start-computer-use = Couldn't start Computer use

# What "Couldn't change ..." names when several Connectors were changed at once. Lowercase: it sits inside a sentence.
app-the-connectors = the Connectors

# The notice when saving a Connector's setting failed. `subject` is the Connector's name, or "the Connectors"; `error` says why.
app-couldnt-change-connectors = Couldn't change { $subject }. Try again. ({ $error })

# The notice when reading Ensemblr's Projects failed. `what` is the sentence saying it, `error` why.
app-links-read-failed = { $what }. ({ $error })

# The folder chooser's confirm button (it attaches the chosen Folder).
app-attach = Attach

# What the UI says when the folder chooser can't open on Linux. The portal package names stay as written.
app-no-file-chooser-linux = Concierge couldn't open a file chooser. Install an XDG desktop portal that has one, such as xdg-desktop-portal-gtk or xdg-desktop-portal-kde.

# What the UI says when the folder chooser can't open on macOS.
app-no-file-chooser-macos = Concierge couldn't open a file chooser.

# What a picture's placeholder says when the daemon couldn't be asked about it.
app-couldnt-ask-for-it-it-shows-once = Couldn't ask for it. It shows once Concierge is back.

# Why a picture isn't shown: it is outside the Task's Folders.
app-picture-its-outside-this-tasks-folders = It's outside this Task's Folders.

# Why a picture isn't shown: loading pictures from the web is off.
app-picture-pictures-from-the-web-are-off-in = Pictures from the web are off in Settings.

# Why a picture isn't shown: its web address isn't https.
app-picture-its-address-isnt-secure-so-it-wasnt = Its address isn't secure, so it wasn't loaded.

# Why a picture isn't shown: the Task's Access level can't reach the web.
app-picture-this-tasks-access-level-doesnt-reach-the = This Task's Access level doesn't reach the web.

# Why a picture isn't shown: the file doesn't exist.
app-picture-theres-no-such-file = There's no such file.

# Why a picture isn't shown: the file is over the size limit.
app-picture-its-larger-than-10-mb = It's larger than 10 MB.

# Why a picture isn't shown: the file isn't an image.
app-picture-it-isnt-a-picture = It isn't a picture.

# Why a picture isn't shown: the address didn't answer.
app-picture-couldnt-reach-it = Couldn't reach it.

# Why a picture isn't shown: its address is on the local network, which answers can't reach.
app-picture-local-address = It's on this computer's network, which answers can't reach.

# What the dialog says when the Accounts pane was busy at its last step.
app-another-request-about-the-accounts-is-running = Another request about the Accounts is running. Try again in a moment.

# The notice when deleting a Memory file failed. `name` is the file's name, `error` why.
app-couldnt-delete-memory-file = Couldn't delete { $name }. Try again. ({ $error })

# The start of a failure notice: changing the Task's model failed. A reason follows it.
app-couldnt-change-the-model = Couldn't change the model

# The start of a failure notice: changing the Task's thinking level failed. A reason follows it.
app-couldnt-change-the-thinking-level = Couldn't change the thinking level

# The start of a failure notice: changing the Task's agent (Harness) failed. A reason follows it.
app-couldnt-change-the-agent-for-this-task = Couldn't change the agent for this Task

# The start of a failure notice: changing which Account a Task syncs to failed. A reason follows it.
app-couldnt-change-where-this-task-syncs = Couldn't change where this Task syncs

# The start of a failure notice: changing the Task's Access level; `access` is the level's name failed. A reason follows it.
app-couldnt-change-access = Couldn't change the Access level to { $access }

# The start of a failure notice: turning a Grant on for a Task failed. A reason follows it.
app-couldnt-switch-grant-on = Couldn't switch { $grant } on

# The start of a failure notice: turning a Grant off for a Task failed. A reason follows it.
app-couldnt-switch-grant-off = Couldn't switch { $grant } off

# The open panel's button when Open with… asks which app to use.
app-open = Open

# What the Share picker says when there is nothing to send.
app-theres-nothing-to-share = There's nothing to share.

# What the Share picker says when the shortcut found no selected text and the clipboard is empty.
app-no-text-is-selected-and-the-clipboard = No text is selected, and the clipboard holds none.

# Notice when the AppImage couldn't install itself as the app started. { $reason } is the system's own error, in English.
app-couldnt-set-up-start-at-login = Concierge couldn't set itself up to start at login. Run the AppImage with --install in a terminal to try again. ({ $reason })
