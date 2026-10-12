# An Automation's prompt opens in the user's editor from a file the UI writes

Real prompts run to many sections, and THE-281 asked for "Open in editor" on the Automation screen's Prompt tab: the prompt opens in the user's own editor, the way a Project's Instructions do, and a save there comes back. Instructions are a file Claude Code reads, so opening them is the whole job. A prompt isn't a file. The daemon keeps it with the Automation, and the screen holds a draft of it until Save.

## Decision

**The UI writes the draft's prompt to a file and watches it.** The file is `$XDG_CACHE_HOME/concierge/prompts/<slug>.md` (under `~/.cache` when the variable isn't set), named for the Automation's slug, or `new-automation.md` before the first Save. The directory is readable by the user alone (0700), and so is the file (0600). It holds the prompt followed by one line break, so an editor that adds a final line break changes nothing. The `.md` makes the desktop open it with its Markdown app, and makes the editor highlight it. The UI opens it with `xdg-open`, as it opens Instructions.

**A save in the editor is an edit of the draft.** While the Automation's screen is open, the UI looks at the file every 500 ms. When the file changed and holds a prompt other than the one written or last read, that prompt replaces the draft's. The Prompt tab gets its dot and Save keeps the prompt, as if it had been typed. A save that arrives while Save is on its way waits for the next look.

**The file goes one way once written.** Typing in the screen doesn't write the file again. Choosing "Open in editor" again writes the draft over it.

## Considered options

- **The daemon writes the file and saves what comes back.** Behaviour would stay in the daemon, and the Mac app would get it without work of its own. But a save in the editor would skip the screen's Save and its checks, an Automation that isn't saved has no id to ask about, and edits typed in the screen meanwhile would be lost on the daemon's side. The draft is the UI's (ADR 0043 says the same about composer drafts), so the file that carries it is the UI's too.
- **Watching the file with inotify (`notify`).** A save would come in at once. But editors that save by writing a new file and renaming it need the directory watched and its events filtered, on a thread of its own. Looking twice a second costs one `stat` and follows every way of saving.
- **The runtime directory (`$XDG_RUNTIME_DIR`).** It is emptied at logout. A sandboxed editor, such as one installed with Flatpak, can't see it, while most can see the user's home.
- **Writing the file on every keystroke in the screen**, so both sides always agree. The user's editor would ask to reload the file after each one.

## Consequences

- The prompt can be edited in any editor, and the screen picks up each save. The Automation changes only when the user saves it on the screen.
- A save in the editor replaces whatever was typed in the screen since the file was written.
- Once the user leaves the Automation's screen, saves to the file go nowhere. Opening the prompt in the editor again writes the screen's draft over the file.
- The cache keeps one file for each Automation opened this way, written over each time. Nothing cleans them up.
- The Mac app needs its own way to do this, with `NSWorkspace` and a file presenter. The daemon and its protocol don't change.

Update (ADR 0063): The macOS app runs the same GPUI code. Opening the file goes through the app's `macos` module with `NSWorkspace`.
