# A sandbox shows the packages around a program installed with npm

Applies to Concierge. Extends [ADR 0018](0018-a-sandbox-shows-what-its-level-reaches-and-nothing-that-runs-later.md).

ADR 0018 shows the directories on the login shell's `PATH` and the directory each Harness's program is in. npm puts a link in `<prefix>/bin` to a script deep inside `<prefix>/lib/node_modules`, so the sandbox showed that script's directory and not the package around it. Pi and Codex installed with npm could read neither their own `package.json` nor their dependencies, and didn't start. The default prefixes, Homebrew's on a Mac, `~/.npm-global`, nvm and volta worked, because the sandbox shows them whole. A prefix of your own didn't, and neither did fnm's on macOS.

## Decision

**Below Full access, a Task reads the outermost `node_modules` directory around the program of the Harness it runs, links resolved, and can't write it.** The outermost one holds the package, its own dependencies and the ones installed beside it. Nothing else of the prefix is shown for it. No other program brings its packages: not another `PATH` entry, and not another installed Harness. A Task whose Harness is inside no `node_modules` gets the rules it had, whatever else is installed. Homebrew has a rule of its own ([ADR 0311](0311-a-sandbox-shows-the-parts-of-a-homebrew-prefix-its-programs-need.md)): the `lib` it shows holds the npm packages installed globally in that prefix.

Two places don't get the rule:

- `node_modules/.bin` itself. It holds a project's installed commands, not one package.
- A `node_modules` the sandbox hides on purpose: a secret, another Harness's home or the daemon's own files.

**For a Harness pnpm 11 installed globally, the sandbox shows `global/v11` and `store/v11/links`.** pnpm puts each global command in `$PNPM_HOME/bin` as a shell script, which runs a package in `$PNPM_HOME/global/v11`, where it is a link into `$PNPM_HOME/store/v11/links`. The program needs neither the store's content files nor its index, so they aren't shown. Either of the two directories is left out if it is a link, or has one on the way from the pnpm home. A Task that can write the home could plant such a link, and showing its target would show a later Task whatever it points at. A store the sandbox keeps as a cache, as on Linux, stays a cache. This covers pnpm's default home on a Mac, `~/Library/pnpm`, and one set with `PNPM_HOME`. It was checked against pnpm 11.29.1.

The rule goes on before the Task's Folders, so a Folder that is that `node_modules`, or one inside it, stays writable: that is the user's own grant. A `node_modules` inside a Folder is read-only, and on Linux is mounted over the Folder, which stays one bind (ADR 0301).

## Considered options

- **Show the packages of every program on the `PATH` and of every installed Harness.** A directory that has nothing to do with the Task, or a Harness it doesn't run, would widen what it reads.
- **Show only the package's own directory.** Dependencies npm installed beside it, and pnpm's in `.pnpm`, would stay out of reach.
- **Show the whole prefix.** It holds more than packages, and a prefix can be any directory the user chose.
- **Show the whole of pnpm's `global` and `store`.** The store holds every file pnpm has fetched, and no global program needs them.
- **Say why Pi can't start.** There is nothing for the user to decide once the packages are readable.

## Consequences

- In a global install, the outermost `node_modules` holds every package installed under that prefix, so a Task on that Harness can read them all.
- At Home access a Task could write most of its own Harness's installed package, code that later runs outside the sandbox. It can't now. Updating the program from inside such a Task fails.
- A Home access Task on another Harness can still write that package, as before.
- A dependency that is a link out of `node_modules`, as after `npm link`, shows as a link only.
- pnpm 10 keeps its global commands in `PNPM_HOME` itself, so that whole directory is on the `PATH` and shown, as before.
- A pnpm store moved elsewhere with `store-dir` isn't shown, and a program that links into it doesn't start. The same holds for a pnpm home whose `global` or `store` is a link.
- Ensemblr doesn't sandbox its Harnesses, so nothing changes there.
