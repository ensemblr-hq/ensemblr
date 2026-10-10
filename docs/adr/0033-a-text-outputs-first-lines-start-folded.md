# A text Output's first lines start folded

ADR 0031 gave every text file among a turn's Outputs a card with its first six lines. A turn that writes several notes or scripts then fills the history with their opening lines, most of which the user won't read there, and the user asked for the cards to take less room.

## Decision

**A text file's card starts with its first lines folded.** It shows the file's icon, name, type and size, and a button that opens the first lines under them. A click on the button opens or folds them. A click anywhere else on the card still opens the file in the app the desktop picks, as it does on a picture's tile.

**The view keeps which cards are open, by turn and file.** The same file can be an Output of several turns, and opening its lines in one leaves it folded in the others. Like the turns the user opened (ADR 0031), this is the view's own state: it goes when the view does, and reading the history again folds every card.

## Considered options

- **Opening the lines with a click on the card.** A click on any Output opens the file, here and in the Outputs panel. Giving text cards a different click would leave them no way to open the file.
- **Keeping open cards by file alone.** Opening a file's lines in one turn would open them in every turn that touched it.

## Consequences

- Picture tiles don't change. Only text cards fold.
- Folded text cards are all one height, so a row of them lines up.
