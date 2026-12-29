# A sandbox shows the parts of a Homebrew prefix its programs need

Applies to Concierge. Extends [ADR 0018](0018-a-sandbox-shows-what-its-level-reaches-and-nothing-that-runs-later.md) and [ADR 0298](0298-a-sandbox-shows-the-packages-around-a-program-installed-with-npm.md).

ADR 0018 shows the directories on the login shell's `PATH`. Homebrew's `bin` holds links into `Cellar`, so a sandbox showed the links and not the programs. `/opt` and `/usr/local` are shown whole, which covers Homebrew on a Mac. On Linux the prefix is `/home/linuxbrew/.linuxbrew`, and nothing from it started, `node` included.

## Decision

**Every level below Full access reads what programs need of a Homebrew prefix around a program directory, and can't write it.** A directory is a prefix when it has `bin/brew` and a `Cellar` or a `Caskroom`, and doesn't hold the home directory. No path is named, so a prefix in `~/homebrew` works the same way.

Shown: `Cellar`, `Caskroom`, `opt`, `lib`, `include`, `share`, `etc/ca-certificates`, and `cert.pem`, `certs` and `openssl.cnf` of each `etc/openssl@*`. A place that leads out of the prefix isn't shown, and neither is one a rule already hides.

Not shown: `var`, which holds the data and logs of services; the rest of `etc`, where passwords and private keys live; `Homebrew` and `Library`, which hold the clone and private taps. So `brew` itself doesn't run in a Task.

**Where the Task writes the prefix, what the user's next `brew` runs outside the sandbox is read-only,** and a missing one can't be made: the places above, `bin`, `sbin`, `etc`, `Homebrew`, `Library` and `.git`. That is a prefix in the home directory at Home access, or one a Folder holds. A Folder attached inside one of these places stays writable: the user granted it. A place that is a link out of the prefix keeps the link itself read-only. Its target is made read-only if the Task writes it, through another Folder too, except where the target is itself an explicitly attached writable Folder. Otherwise it is left as it was, so nothing hidden is shown.

## Considered options

- **Show the whole prefix.** `var` and `etc` hold data and secrets.
- **Show `/home/linuxbrew` by name.** A prefix in the home directory or elsewhere would still fail.

## Consequences

- A `Cellar` linked to another disk isn't shown, so its programs don't start.
- A program that reads its configuration from the prefix's `etc` starts with its defaults, except at Home access for a prefix in the home directory.
- In a writable prefix, a place that is a link to somewhere else the Task writes makes that place read-only too, unless the place itself is an explicitly attached writable Folder.
- On Linux, a Folder that holds a prefix stays one bind (ADR 0301). A new file at the top of the prefix itself fails while a part it would keep read-only, such as `sbin`, is missing.
- Ensemblr doesn't sandbox its Harnesses, so nothing changes there.
