# A sandbox shows the packages around a program installed with npm

Applies to Concierge. Extends [ADR 0018](0018-a-sandbox-shows-what-its-level-reaches-and-nothing-that-runs-later.md).

ADR 0018 shows the directories on the login shell's `PATH` and the directory each Harness's program is in. npm puts a link in `<prefix>/bin` to a script deep inside `<prefix>/lib/node_modules`, so the sandbox showed that script's directory and not the package around it. Pi and Codex installed with npm could read neither their own `package.json` nor their dependencies, and didn't start. The default prefixes, Homebrew's on a Mac, `~/.npm-global`, nvm and volta worked, because the sandbox shows them whole. A prefix of your own didn't, and neither did fnm's on macOS.

## Decision

**Every level below Full access reads the outermost `node_modules` directory around a program directory, links resolved, and can't write it.** The outermost one holds the package, its own dependencies and the ones installed beside it. Nothing else of the prefix is shown for it. A program inside no `node_modules` gets the rules it had.

Two program directories don't get the rule:

- `node_modules/.bin` itself. As a `PATH` entry it stands for a project's installed commands, not for one package.
- One whose `node_modules` the sandbox hides on purpose: a secret, another Harness's home or the daemon's own files.

**pnpm 11's global packages are shown the same way.** It puts each global command in `$PNPM_HOME/bin` as a shell script, and the packages in `$PNPM_HOME/global`, as links into `$PNPM_HOME/store`. So for a `bin` directory with `global/v11` beside it, `global` and `store` are read too. A directory the sandbox already decides for itself, such as the store it keeps as a cache on Linux, stays as it was. This covers pnpm's default home on a Mac, `~/Library/pnpm`, and one set with `PNPM_HOME`.

The rule goes on before the Task's Folders, so a Folder that is that `node_modules`, or one inside it, stays writable: the user granted it. A `node_modules` inside a Folder is read-only.

## Considered options

- **Show only the package's own directory.** Dependencies npm installed beside it, and pnpm's in `.pnpm`, would stay out of reach.
- **Show the whole prefix.** It holds more than packages, and a prefix can be any directory the user chose.
- **Say why Pi can't start.** There is nothing for the user to decide once the packages are readable.

## Consequences

- In a global install, the outermost `node_modules` holds every package installed under that prefix, so a Task can read them all.
- At Home access a Task could write most of an installed package, code that later runs outside the sandbox. It can't now. Updating the program from inside such a Task fails.
- A `PATH` entry inside a package shows that package's `node_modules` too, whichever Harness the Task runs on.
- A dependency that is a link out of `node_modules`, as after `npm link`, shows as a link only.
- pnpm 10 keeps its global commands in `PNPM_HOME` itself, so that whole directory is on the `PATH` and shown, as before.
- A pnpm store moved elsewhere with `store-dir` isn't shown, and a program that links into it doesn't start.
- Ensemblr doesn't sandbox its Harnesses, so nothing changes there.
