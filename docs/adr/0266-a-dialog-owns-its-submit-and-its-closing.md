# A dialog owns its submit and its closing

Refines ADR 0129. ADR 0263 stands.

gpui-component closes the newest dialog, whichever it is, and an `ssh` question can open over a dialog that waits for a Machine. So each dialog tracked its own wait, its own refusal and whether the user had left. They did it in five different ways, and eight of them could close a neighbour. Enter was wired apart from the button. It closed two dialogs without doing their work, and in one it deleted a Workspace for good while doing nothing in the next.

## Decision

A dialog is a view that implements `ensemblr_ui::dialog::Dialog`. It gives its title, its button's words and the work behind the button. The module draws the rest and owns the life of a submission. A question with nothing to fill in is `dialog::confirm`.

- **Enter presses the button in the accent.** A button in any other look needs its own press, and Cancel has the focus as such a dialog opens. That covers everything destructive, trusting an SSH host and restoring files.
- **One submission at a time.** A refusal stays in the dialog with what the user typed. Success closes that dialog and no other. If another dialog covers it, it closes once it is on top.
- **The user can always leave a dialog,** also while it works. Leaving counts at once, before the fade. The work runs on unless it asks whether the user is still there, and a refusal that comes later is a notification.
- **A dialog has Cancel or a ×, never both.** One with a button has Cancel. One to read has a ×. A search has neither.

## Considered options

- **Keep Enter for destructive questions.** It saves a Tab. It also lets a held key, or the Enter that opened the question, delete work.
- **Hold a dialog open while it works.** A clone can take minutes, and ADR 0263 lets the user leave it.
- **A kind per dialog** (question, form, info, search). Whether it has a button and a title says the same thing, and can't disagree with what the dialog draws.

## Consequences

- A source scan keeps the library's open, close and `on_ok` calls inside the module.
- A dialog can end without the user: today only the question before an update restarts the app does. It uses a function private to `ensemblr-ui`.
- A dialog can't stay open after a success to do something more. Its view changes its own body and words and keeps the dialog, or defers the next step.
