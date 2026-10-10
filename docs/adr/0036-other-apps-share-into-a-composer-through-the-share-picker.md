# Other apps share into a Task's Composer through the Share picker

Linux has no single share sheet. Each desktop and each family of apps hands files, links or text to another app its own way: Open with, the file managers' context menus, KDE's Share menu, a browser extension, the selected text under a global shortcut. The user asked for Concierge in all of them, ending in one small picker that puts what was sent into a Task's Composer.

## Decision

**Every way in ends in `concierge-linux --share`.** A second launch hands the Share to the running app over the session bus (ADR 0020) through a new method, `Share(share, platform_data)`. Its `a{sv}` carries `files`, `links`, `text`, `title`, and `task` or `new` to skip the picker. Open with, the main desktop entry's `%U`, a `concierge://share` link, the file managers' menus and KDE's plugin pass files and URLs as arguments. `concierge share` and the browser's native messaging host (`concierge browser-host`) write the Share as JSON to `concierge-linux --share --json` on stdin, and wait for one line on stdout that says whether the running app took it or the app started with it. `--share-selection`, and a second GlobalShortcuts portal shortcut called "Send selection to Concierge", open the picker first and read the primary selection, or the clipboard when nothing is selected, once the picker has the keyboard. On Wayland only the focused client gets either.

**A Share is untrusted.** `concierge-core`'s `Share` checks everything that comes in, and the app checks it again when it arrives over D-Bus. Only an absolute path is a file, and at most 20 files are kept, as many as one message takes. A link is one line that starts with a `scheme://`. Text loses its control characters and the characters that reorder text, and is cut at 100,000 bytes. A `concierge://share` link carries `text`, `url` and `title` and nothing else: no file and no Task, so a web page can neither attach a file nor choose where its text goes.

**Nothing is sent.** Picking a Task in the picker, or `--task` and `--new` on the command line, opens the Task in the Main window with the Share in its Composer. Files become Attachments; the text, the title and the links go after whatever the field held. The app keeps a Share for a Task until that Task's Composer opens and takes it. Only Send sends it.

**The picker floats where the Quick panel does**: a layer surface on the overlay layer where the compositor has layer shell, and a borderless window elsewhere (ADR 0020). It shows what is being shared, a search field, "New Task" and the most recently active Tasks with their Project and when they were last active. With nothing typed, "New Task" comes first. Typing keeps the Tasks whose Title or Project holds every word and puts "New Task" last, so Enter takes the best match. Tab moves a new Task through no Project and then each Project. A second Share that arrives while the picker is open is added to the first.

**Each file manager's menu is a small file in the package.** The Nix package installs a "Send to Concierge" desktop entry that menus hide, with a list of common file types, plus a Dolphin service menu, a Nemo action and a Thunar Send To entry. All of them start the app by its store path. Nautilus reads its Scripts menu only from `~/.local/share/nautilus/scripts`, so the home-manager module links a script there. The AppImage installs the desktop entries; the file managers' menus and the plugins below are for Nix users.

**KDE's Share menu needs a compiled plugin.** Purpose, the framework behind that menu, loads Qt plugins it finds on `QT_PLUGIN_PATH`. `concierge-purpose` is a small Export plugin, modelled on Purpose's own Telegram plugin, that starts `concierge-linux --share` with the URLs it is given. It is a package of its own, built against the Qt and KF6 of the flake's nixpkgs. The home-manager module installs it only when asked (`share.kde.enable`), because it pulls Qt and KF6 into a profile that may have neither.

**The browser extension is one script with two manifests**, because Firefox and Chromium name an MV3 background script differently. It adds "Send to Concierge" to the context menu of a page, a link, an image and selected text, and sends the URL, the title and the selected text to the native messaging host. It never reads the page. The Chromium manifest carries a fixed public key, so the extension id the host's manifest allows stays the same wherever the extension is loaded from. The home-manager module puts the host's manifest where Firefox, Chromium, Chrome and Brave look for it, and links the unpacked extension to `$XDG_DATA_HOME/concierge/browser`.

## Considered options

- **Routing a Share through the daemon.** The CLI and the browser host would need no D-Bus, and the Mac app could listen for the same message later. But a draft lives in the UI, not in a Task's history, and the daemon can't start the UI when it isn't running. The UI's bus name already does both.
- **Passing text and links as arguments.** It is simpler for the CLI, but any user on the machine can read another user's arguments in `/proc`.
- **A Thunar custom action.** Thunar keeps every custom action in one file, `~/.config/Thunar/uca.xml`, which the user edits from Thunar itself, and home-manager would replace it. Thunar's Send To menu reads a directory of desktop entries instead, so Concierge adds one there.
- **A nautilus-python extension.** It would put the item at the top of the menu rather than under Scripts, but it needs nautilus-python installed.
- **`application/octet-stream` as the share entry's only type.** GLib doesn't count it as a parent of other types when it lists the apps for a file, so the entry would show for no file at all.

## Consequences

- A desktop can open a file with the share entry by default only when no `mimeapps.list` on the system names a default for the file's type and the entry's id sorts before the other apps for it. The entry lists base types that desktops ship defaults for (pictures, PDF, plain text, office documents, common audio and video), not their subtypes, which still offer it among related apps. After installing, `xdg-mime query default <type>` shows which app opens a type.
- Release builds of Firefox install only signed extensions. Until the extension is signed on addons.mozilla.org, Firefox users load it as a temporary add-on, or run Developer Edition or Nightly.
- The Qt plugin loads only into the Qt it was built against, so the flake's `nixpkgs` input should follow the one the user's Plasma comes from.
- The daemon and its protocol don't change.
