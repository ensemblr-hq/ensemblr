# Sending files, links and text to Concierge on Linux

Other apps can send files, links and text to Concierge. The Share picker opens: pick a Task, or start a new one, and Concierge opens it in the Main window with what you sent in the Composer. A [command](#the-terminal) that names the Task or asks for a new Chat skips the picker. Files become Attachments, and text and links go into the message field. Nothing reaches an agent until you press Send.

What comes in is treated as untrusted. Concierge keeps at most 20 files, 20 links of at most 8 KiB each and the first 100,000 bytes of text, drops control characters and characters that show nothing, and never sends anything by itself. ADR 0039 has the details.

## The Share picker

The picker drops in where the Quick panel does. At the top it shows what is being shared. Below that are a search field, "New Task", and your most recently active Tasks with their Project and when they were last active.

| Key | What it does |
| --- | --- |
| Typing | Keeps the Tasks whose Title or Project holds every word you type. "New Task" moves to the end, so Enter takes the best match. |
| Up, Down | Moves between the rows. |
| Tab, Shift+Tab | Picks the Project a new Task goes in: no Project, then each Project in the sidebar's order. |
| Enter | Puts what is shared in the selected Task's Composer and opens the Task. |
| Esc | Closes the picker without sharing anything. |

Clicking a row works too. If something else is shared while the picker is open, it is added to what the picker already holds.

On Hyprland the picker's layer namespace is `concierge-share-picker`, for a `layerrule` like the Quick panel's.

## Open with

Concierge installs a second desktop entry, "Send to Concierge", for common file types: pictures, PDF, plain text, office documents, and common audio and video. It doesn't show in the app launcher, but it does show in Open with, so file managers, image viewers, screenshot tools such as Flameshot, mail attachments, and Flatpak apps (through the desktop portal's app chooser) can all send to Concierge. The list has no HTML or archive types, because a desktop with no default for those could pick Concierge to open them. Files of a type the entry doesn't list, such as Markdown, usually still offer it among the related apps.

The entry is never meant to become the app that opens a file when you double-click it. Desktops name their default apps in `mimeapps.list`, and Concierge doesn't touch that. If a file type opens the Share picker on double-click, set the default you want in your desktop's settings. `xdg-mime query default image/png` shows the default for a type.

Dropping files on Concierge's icon in Plasma's task manager, or in a dock that takes dropped files, opens the picker with them too.

## File managers

| File manager | Where to find it |
| --- | --- |
| Dolphin | "Send to Concierge" in the context menu of any file. |
| Nautilus | Scripts, then "Send to Concierge". The home-manager module installs the script; turn it off with `programs.concierge.share.nautilus = false`. |
| Nemo | "Send to Concierge" in the context menu of files. |
| Thunar | Send To, then "Concierge". |

All four come with the Nix package. The AppImage doesn't install them; use Open with instead.

Dolphin may need a restart to find a new menu. Folders can't be shared: a message takes files only. Dolphin hands remote files (`smb://`, `sftp://`, `mtp://`) over as links, not as Attachments.

## KDE's Share menu

Spectacle, Gwenview and Okular have a Share menu with entries such as "Copy to Clipboard" and "Send via Telegram". Each entry is a Qt plugin, and Concierge's is the package `concierge-purpose`. Turn it on in home-manager:

```nix
programs.concierge.share.kde.enable = true;
```

The plugin is built against the Qt and KDE Frameworks of the flake's nixpkgs, and it loads only into the Qt it was built against. Make the flake's `nixpkgs` follow the one your Plasma comes from (`concierge.inputs.nixpkgs.follows = "nixpkgs";`). Restart the app whose Share menu you use after switching. The AppImage can't carry the plugin, so on KDE the AppImage offers Open with only.

## Selected text

The global shortcut "Send selection to Concierge" sends the text selected on screen, or the clipboard's text when nothing is selected. Concierge asks the desktop for it through the GlobalShortcuts portal, along with the Quick panel's, and suggests Ctrl+Alt+S. KDE Plasma and GNOME ask you to confirm it the first time.

Where there is no portal, bind `concierge-app --share-selection` to a key yourself, the way [Opening the Quick panel on Linux](linux-quick-panel.md) describes for `--quick-panel`. In Hyprland:

```
bind = CTRL ALT, S, exec, concierge-app --share-selection
```

The picker opens first and reads the selection once it has the keyboard: on Wayland, only the window with the keyboard can read the selection.

## Browsers

The "Send to Concierge" extension adds a context menu item for a page, a link, an image and selected text in Firefox, Chromium, Chrome and Brave. It sends the page's address and title, a link's or picture's address, or the selected text; it doesn't read the page. The home-manager module installs the native messaging host the extension talks to, for the browsers in `programs.concierge.share.browsers` (all four by default), and links the extension to `~/.local/share/concierge/browser`.

- Chromium, Chrome and Brave: open `chrome://extensions`, turn on Developer mode, choose "Load unpacked" and pick `~/.local/share/concierge/browser/chromium`.
- Firefox: release builds install only extensions Mozilla has signed, and this one isn't signed yet. Load `~/.local/share/concierge/browser/firefox/manifest.json` from `about:debugging#/runtime/this-firefox` as a temporary add-on, which lasts until Firefox restarts, or use Developer Edition or Nightly with `xpinstall.signatures.required` set to `false` and install `~/.local/share/concierge/browser/concierge-firefox.xpi`.

Browsers installed as a snap or a Flatpak can't start native messaging hosts, so the extension can't reach Concierge from them. Ubuntu's default Firefox is a snap: use a Firefox from Mozilla's tarball or a distribution package.

[integrations/browser/README.md](../integrations/browser/README.md) has the details, including the message the extension sends.

## Links and bookmarklets

Concierge handles `concierge://share` links with three optional parameters: `text`, `url` and `title`. A link can't attach files or pick a Task, so any web page may offer one safely; the browser asks before it opens one. This bookmarklet shares the page you are on and the text you selected in it:

```
javascript:location.href='concierge://share?url='+encodeURIComponent(location.href)+'&title='+encodeURIComponent(document.title)+'&text='+encodeURIComponent(getSelection())
```

From a script, `xdg-open 'concierge://share?text=Hello'` does the same.

## The terminal

```sh
concierge share notes.md report.pdf      # the Share picker, with two files
echo "some text" | concierge share        # piped text
concierge share --text "Look at this" https://example.com
concierge share --new photo.png           # straight into a new Chat
concierge share --task 0190f0e2 notes.md  # straight into a Task, by the start of its id
```

`concierge share` starts the app if it isn't running. It reads stdin when you give it no files, links or `--text` and stdin isn't a terminal. With `--task` or `--new` it skips the picker; the message still waits in the Composer for you to send it. From the AppImage, run `EnsemblrConcierge-<version>-x86_64.AppImage cli share …`.

`concierge-app` takes the same things directly, for scripts and launchers: `concierge-app --share [--task ID | --new] [--text TEXT] [--url URL] [--title TITLE] [FILE | URL ...]`. Files and links given without `--share` are shared too, which is how desktops pass them.

Over D-Bus, the running app takes a Share with `Share(a{sv} share, a{sv} platform_data)`:

```sh
gdbus call --session --dest dev.ensemblr.concierge \
  --object-path /dev/ensemblr/concierge \
  --method dev.ensemblr.concierge.Control.Share \
  "{'text': <'Hello'>, 'files': <['/tmp/a.png']>}" "{}"
```

The keys are `files` and `links` (arrays of strings), `text` and `title` (strings), and `task` (a Task id) or `new` (`true`) to skip the picker.
