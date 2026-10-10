# Ctrl+V in a composer attaches copied files and pictures

Dragging files onto the Main window's composer attached them, but pasting didn't. Files copied in a file manager reached the composer as their paths in plain text, and a copied screenshot pasted nothing. GPUI's clipboard on Linux reads only text and pictures: on Wayland the text when there is any and a picture otherwise, on X11 a picture first. On neither does it read the `text/uri-list` a file manager puts on the clipboard with the files it copied. The Quick panel took no Attachments at all. The user asked for Ctrl+V to attach files and pictures in both composers the way a drop does, while plain text keeps pasting as text.

## Decision

**The composer catches Ctrl+V before its text field** (`ui::paste`):

- When GPUI reads a picture and no text, the picture is kept as a file and attached.
- When GPUI reads text made only of absolute paths and `file:` URIs, or reads nothing, the clipboard may hold copied files, so the composer asks for its file list off the UI thread. Files there are attached instead of their paths. When there are none, the paste goes on to the text field, which pastes the text itself.
- Any other text goes straight to the text field, and nothing else is read from the clipboard, so pasting prose works as it did.

**The app reads the file list itself** (`clipboard`), on a connection of its own for each paste, and leaves GPUI's alone. On Wayland it asks the compositor over `ext-data-control-v1`, or wlroots' older `zwlr-data-control-unstable-v1`. A compositor with neither, such as GNOME's, and an X11 session are read through the X server, Xwayland included, by converting the `CLIPBOARD` selection. The app takes `text/uri-list`, or GNOME's `x-special/gnome-copied-files` when that is all there is, and attaches the `file:` URIs that name files on this machine. The clipboard's owner gets two seconds to answer, and a list longer than 1 MiB isn't read.

**A pasted picture waits in the cache directory.** It is written to `$XDG_CACHE_HOME/concierge/pasted/` (`~/.cache/concierge/pasted/` by default), readable by the user alone, as `pasted-image-<date>-<time>.<format>` with the bytes the clipboard gave. From there it is an Attachment like any other: the daemon copies it into the Task's Scratch when the message goes (ADR 0026). Pictures pasted more than a day ago are removed the next time one is pasted.

**The Quick panel takes Attachments.** Files dropped on it or pasted into it show as chips under its box and go with the next question. They also go when the panel closes before its Chat exists and the app sends the question itself. A question can be Attachments alone, as a message in the Main window can.

## Considered options

- **A second `wl_data_device` on GPUI's own connection.** It would see every type the clipboard offers without depending on a protocol the compositor may lack. But the client would then have two data devices, and a compositor may offer a drag to only one of them, which could take dropped files away from GPUI's.
- **Treating any text of paths as files.** A path copied from a terminal to quote in a message would be attached instead. The file list is what says files were copied.
- **Reading the file list on the UI thread before the field pastes.** GPUI reads its own clipboard that way. On GNOME the first read can start Xwayland, and the window would freeze while it starts.
- **Re-encoding every picture as PNG.** The clipboard nearly always offers PNG already, and a dropped picture in another format is attached as it is too.

## Consequences

- The Linux UI depends directly on `x11rb`, `wayland-protocols-wlr`, `percent-encoding` and `dirs`, which were already in the tree.
- Text that looks like paths pastes a moment later than other text, once the clipboard has said it holds no files.
- On a Wayland compositor with neither data-control protocol and no Xwayland, copied files can't be read, and their paths paste as text.
- `just test-live-clipboard` reads the desktop's clipboard through the compositor and through the X server, to check a file manager's copy on a real session.
