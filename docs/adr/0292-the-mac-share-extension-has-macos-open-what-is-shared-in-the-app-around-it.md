# The Mac Share extension has macOS open what is shared in the app around it

Applies to Concierge. Settles what [ADR 0063](0063-macos-runs-the-gpui-app-with-native-traffic-lights-and-the-system-font.md) and [ADR 0067](0067-the-mac-app-is-a-bundle-the-justfile-builds-and-the-release-signs-and-notarizes.md) left open. Extends [ADR 0039](0039-other-apps-share-into-a-composer-through-the-share-picker.md) to macOS.

macOS starts an app extension only in the App Sandbox. From there it can't reach the running app's socket in Application Support (ADR 0063), which is how `concierge-app --share` hands a Share over. The Mac app also registered no URL scheme and ignored every file macOS had it open.

## Decision

**The extension has macOS open the Share in Concierge.** It calls `NSWorkspace` with the files as they are, and with the text, links and title as one `concierge://share` link. It names the app by path, the Concierge.app its own bundle sits in, so another copy on the Mac never gets the Share. macOS starts that app or uses the one running, and gives it the right to read the files. The app stays in the background and opens the Share picker over the app the user shared from, as the global shortcut does.

**The app takes files and links from anyone who has macOS open them.** GPUI's `on_open_urls` brings them as addresses. They become one Share under ADR 0039's rules, always for the picker: a link still can't attach a file or choose a Task, and any other `concierge://` link shares nothing. macOS brings the first addresses before the app has finished starting, so they wait in a channel, and a start that finds one there doesn't open the Main window.

**The app declares two sets of file types.** macOS lets a sandboxed program open a file only in an app that declares its type, and refuses otherwise. `public.data` and `public.directory` have the handler rank `None`: the extension can open anything in Concierge, and Finder doesn't offer Concierge for it. Thirteen common types (pictures, PDF, plain text, RTF, audio and video) have the rank `Alternate`, which puts Concierge in Finder's Open With as on Linux. Every Mac has an Apple app for each of the thirteen, so Concierge is never the only app for a type and never becomes the default. Office documents, archives and other types are left out for that reason.

**What has no lasting file becomes one in the app's cache folder.** Some apps share a picture from memory, or as a file macOS deletes at once. Others export one to a temporary folder, or keep it in the user's Library, where it may be gone, or closed to the daemon, when the message goes. Files on iCloud Drive and other cloud drives are in the Library too and stay where they are. The extension writes a copy of each to `~/Library/Caches/concierge/pasted`, where the app keeps pasted pictures (ADR 0035) and clears those older than a day that wait for no message. It does so at its start, at each paste and at each Share. A sandbox exception in the extension's entitlements opens that folder and nothing else. A picture shared from memory arrives as an archived `NSImage`, which is no picture format, so the extension writes it as a PNG.

**It is written in Rust**, in the crate `concierge-share`, through `objc2` like the rest of the Mac app. `main` calls `NSExtensionMain`, which Foundation exports. The Share menu insists that the principal class is a view controller, so it is one, with an empty view. The extension has no window. When it can't hand a Share over, it ends the request with an error and logs the reason through `syslog`, because the system's log hides what `NSLog` writes. The line holds error codes and no file names.

**The extension is a part of the bundle like any other.** `bundle.sh` puts it in `Contents/PlugIns/ConciergeShare.appex`. `sign.sh` signs it before the app, with the hardened runtime and entitlements of its own. The checks for `/nix/store` libraries, architecture, least macOS version and signing team cover it, and the release refuses an app whose extension is missing or not sandboxed.

## Considered options

- **An app group both sides can read.** The extension would leave the Share in the group's folder and then wake the app. It needs a Team ID, so it doesn't work in the ad hoc builds `just bundle` makes, and the app would need code to watch, copy and clear that folder. Opening files needs neither.
- **Leaving a copy in the extension's own container.** The daemon reads an Attachment when the message goes, and macOS asks the user before one program reads another's container.
- **Swift for the extension**, which ADR 0063 allows. It would bring a second toolchain into the build for about 500 lines.
- **`Alternate` for every file.** Tried on macOS 27. macOS leaves such an app out of most Open With menus anyway, and a rank other than `None` leaves room for it to become the default for a type no other app takes.
- **Bringing Concierge to the front.** The picker needs no active app, and leaving the user's app in front matches the global shortcut.

## Limits

- The Share menu offers Concierge for at most 100 pictures or films at once, because each one without a lasting file is copied before the app counts them. The app keeps 20 files and says how many it left out.
- When an app fails to hand over some of what it shares, or keeps quiet for two minutes, the picker opens with the rest. Only the log says that something is missing.
- When another copy of Concierge is running, the one around the extension starts, finds the other holding the single instance and exits, so that Share is lost.
- macOS leaves a new extension off until the user turns it on in System Settings. The guide says where; the app doesn't.
- `concierge share` on macOS, a Services entry and the browser extension are still missing.

Ensemblr has no Shares, so nothing changes there.
