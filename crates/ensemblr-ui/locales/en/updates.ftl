ui-updates-title = Updates
ui-updates-automatic = Automatic updates
ui-updates-off = Automatic updates are off. The app won’t check for, download or install updates.
ui-updates-wait = Waiting for update status…
ui-updates-offline = Update status is unavailable while the app is disconnected.
ui-updates-developer = This developer build doesn’t update itself.
ui-updates-nix = Nix manages updates for this copy.
ui-updates-homebrew = Homebrew manages updates for this copy.
ui-updates-current = The app is up to date.
ui-updates-checking = Checking for updates…
ui-updates-progress = Downloading the update ({ $percent }%).
ui-updates-downloaded = Downloading the update ({ $size } KiB received).
ui-updates-ready = Version { $version } is ready to install.
ui-updates-installing = Installing the update…
ui-updates-failed = Couldn’t update. { $reason }
ui-updates-retry = Couldn’t install version { $version }. { $reason } The update is still ready to retry.
ui-updates-rolled-back = Update { $version } was rolled back. The previous version is running.
ui-updates-unsupported = Updates aren’t available in this build.
ui-updates-changed = The update changed. Check the current version before restarting.
ui-updates-unavailable = There’s no update ready to install.
ui-updates-translocated = Move this app to Applications, then reopen it to update.
ui-updates-not-writable = The app can’t write to this folder. Download the new version and put it in a folder you can write to.
ui-updates-other-volume = The app is on another volume. Download the new version to replace this copy.
ui-updates-swap-unsupported = This file system can’t replace the app safely. Download the new version to install it.
ui-updates-extracted = This AppImage was unpacked. Download the new AppImage and run it directly.
ui-updates-available = Version { $version } is available.
ui-updates-restart = Restart to update
ui-updates-restart-command = Restart to Update
ui-updates-dismiss = Dismiss
ui-updates-download = Download update
ui-updates-confirm = Install version { $version } and restart?
ui-updates-waiting-messages = Messages waiting to be delivered may not go through.

ui-updates-preference-failed = Couldn’t save the update setting. { $reason }

ui-updates-busy =
    { $count ->
        [one] Restarting will interrupt { $count } item in progress.
        *[other] Restarting will interrupt { $count } items in progress.
    }
