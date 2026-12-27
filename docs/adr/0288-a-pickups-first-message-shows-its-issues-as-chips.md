# A pickup's first message shows its issues as chips

Applies to Ensemblr. Amends ADR 0275 and ADR 0281.

A pickup's first message held each issue's link as text, and the same issues again as attachments above it. An issue the user picks with `#` is a chip in the words.

## Decision

**Each issue of a pickup is a chip in its first message, after the prompt, as a `#` pick puts one there.** The chip is named after the identifier (`ENG-1`, `#42`) and opens the issue's page. Nothing is attached beside the text. The title is still cut from a Linear link. The protocol doesn't change, and a message recorded before this one keeps its links.

**In a slash command an issue or a pull request reaches the Harness as its URL.** Its `<attached_link>` follows the command with the other attachments. This holds for every message that starts with `/`, also for a `#` pick the user typed into one. In any other message the chip becomes its `<attached_link>` in place, as before. A plain `/goal` command, with no chip or attachment, is sent as it was.

So a command a pickup sends reads the same arguments as before.

## Considered options

- **The `<attached_link>` in the command itself**, as a `#` pick sent it until now. Rejected: it has spaces, so a command that reads `$1` would get `<attached_link`, and a Pi prompt template passes on only the arguments it names.
- **Drawing the links in the text as chips in the app alone.** Rejected: the app would have to guess which links are issues, and they would still be shown twice.
