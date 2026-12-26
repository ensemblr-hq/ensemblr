# A doubtful word in a command line is read both ways

Several parts of both apps read a shell command line without running it. Each had to know where the command behind `sudo` or `env` starts, and either kept a table of the options that take a value or skipped options alone. When it didn't know that an option takes a value, the reader took the value for the program and missed the command after it. Every review found another missing option, and each fix added a row. `env -S`, which splits a string by rules of its own, needed a parser that kept growing too.

## Decision

**When a word could be an option's value or the program, read it both ways and let either reading count.** A missing option can then add a match but never hide one. Three readers work this way:

- **Concierge's approval** (ADR 0084) keeps its tables, because it has to know what a delete touches. It reads a command again without an option it doesn't know and the word after it. It reads both a runner's script (`flock -c`) and the command the runner wraps. It keeps at most 64 readings of one command, and asks when there are more. It always asks about `env -S`, and never offers to allow it for the rest of a Task.
- **Ensemblr's policy** (AFK's list, the Harness launch, the `ensemblr` CLI, the compute queue) knows only the wrapper options that mean the same in every version of the wrapper. The word after any other option is a possible program, and so is the next. The walk stops at the first word that can only be the program.
  - The operand `timeout` and `flock` take is never the program: `flock /tmp/ensemblr cat README.md` runs `cat`. Behind an unknown option, a word is read as the option's value and as that operand.
  - A string for `env` or `flock` that holds a blank, and stands behind an unknown option or is written onto one, is read twice: as a script, with the words after it, each kept whole, and as the path of a program, which may hold a blank too (`/Applications/GitHub Desktop.app/…/git`). A value of `flock` that holds shell syntax, such as `flock -c 'true;git push'`, is a script as well. A string for `env` is read as more of `env`'s own arguments, since options may lead it. Past four scripts in one command, the command can't be read.
  - A word with a `=` may set a variable or be a path, as `build=debug/bin/git` is. It is a possible program, and the walk goes on past it. Behind `env` it only sets a variable.
  - A shell's `-c` script is the first word after the `-c` that is neither an option nor an option's value. `-o` and `-O` take a value. Behind an option the reader doesn't know, that word and the next are both read as the script.
- **Ensemblr's refresh after a pull request changes** (ADR 0241) has no table of wrapper options. Behind a wrapper, the word after an option may be its value or the program, and is read as a script too when it holds a blank. The reader stops at the first word that can only be another program.

**Nothing parses `env -S`'s own syntax.** In Ensemblr's policy, a string for `env` that holds a backslash can't be read. Neither can one behind an option that may be `-S` when it holds anything but letters, digits, blanks and ``- _ . / = : , + @ %``: a quote, a `#` and a `;` don't mean to `env` what they mean to a shell. The words after such a string can't be read either. AFK refuses what can't be read, and the Harness and `ensemblr` checks refuse it when it names what they look for.

**The mask that hides secrets in a shown command works on whole shell arguments.** The first secret in an argument hides the rest of that argument. A secret's flag at the end of one argument hides the next one whole. After a construct the mask can't follow, such as `$(` or a here-document, the first secret hides the rest of the command.

## What this accepts

These are not bugs:

- The compute queue and the refresh may miss a command. A missed build runs outside the queue, and the next periodic refresh shows the change.
- AFK may refuse a harmless `env -S` with a quote in its string, and the Harness and `ensemblr` checks one that only mentions the name.
- A here-document behind `env -S` may be refused needlessly: `env -S 'sh -c cat'` only prints its input, but it names a shell.
- A script whose last path names what a check looks for may be refused needlessly, because it is read as a program's path too: `flock l -c 'ls /opt/ensemblr'`.
- A word that is only an argument may count as the program after an option the reader doesn't know. `sudo -E echo gh pr create` causes one needless refresh, and `sudo -E git rm notes.md` one needless prompt in Concierge.
- The mask may hide the rest of a line that holds no other secret.
- `python -c`, script files, aliases and `$CMD` stay unread, as ADR 0084 and ADR 0121 say.

## Considered options

- **Complete the tables.** Options differ between GNU, BSD and each version of a tool, and a gap stays invisible until someone finds it.
- **One shared lexer for every reader.** The lexers caused none of these faults. Concierge needs spans and globs, the policy needs segments and redirections, and merging them would change two gates at once.
- **Parse `env -S` in full.** Almost nobody writes it outside a `#!` line, so a prompt or a refusal costs less than the parser.

## Consequences

- To add a wrapper to the policy or to the refresh, add its name to that reader's one list.
- Concierge's tables and the policy's known options only add precision. A missing row can cost a prompt or a refusal. A wrong row can hide a command, so the policy lists an option only when every version of the wrapper agrees on it.
