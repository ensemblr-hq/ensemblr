# A doubtful word in a command line is read both ways

Several parts of both apps read a shell command line without running it. Each had to know where the command behind `sudo` or `env` starts, and either kept a table of the options that take a value or skipped options alone. When it didn't know that an option takes a value, the reader took the value for the program and missed the command after it. Every review found another missing option, and each fix added a row. In Concierge, `env -S`, which splits a string by rules of its own, needed a parser that kept growing too.

## Decision

**When a word could be an option's value or the program, read it both ways and let either reading count.** A missing option can then add a match but never hide one. Two readers work this way:

- **Concierge's approval** (ADR 0084) keeps its tables, because it has to know what a delete touches. It reads a command again without an option it doesn't know and the word after it. It reads both a runner's script (`flock -c`) and the command the runner wraps. It keeps at most 64 readings of one command, and asks when there are more. It always asks about `env -S`, and never offers to allow it for the rest of a Task.
- **Ensemblr's refresh after a pull request changes** (ADR 0241) has no table of wrapper options. Behind a wrapper, the word after an option may be its value or the program, and is read as a script too when it holds a blank. The reader stops at the first word that can only be another program.

Ensemblr's policy (AFK's list, the Harness launch, the `ensemblr` CLI, the compute queue) doesn't work this way. It has a table of the wrapper options that take a value, and reads each word one way.

**The mask that hides secrets in a shown command works on whole shell arguments.** The first secret in an argument hides the rest of that argument. A secret's flag at the end of one argument hides the next one whole. After a construct the mask can't follow, such as `$(` or a here-document, the first secret hides the rest of the command.

## What this accepts

These are not bugs:

- The refresh may miss a change. The next periodic refresh shows it.
- A word that is only an argument may count as the program after a wrapper's option. `sudo -E echo gh pr create` causes one needless refresh, and `sudo -E git rm notes.md` one needless prompt in Concierge.
- The mask may hide the rest of a line that holds no other secret.
- In Concierge, `python -c`, script files, aliases and `$CMD` stay unread, as ADR 0084 says.

This is a known gap: the policy misses a command behind a wrapper option its table lacks, and one in the string of `env -S`. A walk that read both ways was written for it and taken back out, because it still missed commands the table finds, such as `env` with a program whose path holds a blank.

## Considered options

- **Complete the tables.** Options differ between GNU, BSD and each version of a tool, and a gap stays invisible until someone finds it.
- **One shared lexer for every reader.** The lexers caused none of these faults. Concierge needs spans and globs, the policy needs segments and redirections, and merging them would change two gates at once.
- **Parse `env -S` in full.** Almost nobody writes it outside a `#!` line, so a prompt in Concierge costs less than the parser.

## Consequences

- To add a wrapper to the refresh, add its name to one list.
- Concierge's tables only make it more precise. A missing row can cost a prompt.
- A wrapper option missing from the policy's table can still hide a command from it.
