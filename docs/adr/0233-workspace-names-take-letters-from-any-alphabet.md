# Workspace names take letters from any alphabet

Ensemblr 0.2 ADR 0043 §8 allowed a Workspace name only ASCII letters and
digits, spaces, `.`, `_` and `-`. Under that rule the composers a placeholder
comes from (ADR 0232) read as `Dvorak`, `Saint-Saens` and `ODonnell`. The
user wants every composer's name written correctly.

## Decision

**A Workspace name takes the letters, digits and combining marks of any
script, and apostrophes.** Spaces, `.`, `_` and `-` are still allowed. A leading dot and
a name over 64 characters are still refused. A name is kept in Unicode's
composed form (NFC), so two ways of typing `é` give the same name. A Child
worktree's name follows the same rule.

**Branches stay ASCII.** A slug folds accents away and drops apostrophes:
Dvořák's branch is `dvorak` and O'Donnell's is `odonnell`. A letter with no
ASCII base, such as `ł` or a letter of another script, is left out of the
slug as before.

**Placeholder titles are spelled correctly.** `COMPOSERS` holds each surname
the way the composer writes it (`Saint-Saëns`, `Górecki`, `McCreary`), and
each branch slug is made from that spelling.

**The event format advances to 3 and the protocol to 65.** A previous
release can't read a name outside its rule, so automatic rollback to format
2 is disabled under ADR 0220.
