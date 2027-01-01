# The daemon runs a vendor's installer and sign-in when the user asks

Amended by ADR 0328: in Concierge, a sign-in that replaces a login the Harness still claims runs to its own end.

Both apps drive programs the user installs and signs in to themselves: Claude Code, Codex and Pi, and in Ensemblr also git and `gh`. Until now the apps only pointed at the fix. Ensemblr's Setup checks offered a command to copy or a page to open, and "the app never runs a fix itself" (phase 15). Concierge installed nothing (ADR 0001), though ADR 0050 already lets its daemon start `claude auth login`. Someone who has never opened a terminal met a list of commands at first launch. This ADR lets the daemon take the two steps a vendor's own program can take unattended, and keeps every credential out of our hands.

## Decision

**An Install and a Sign-in are Fixes the daemon runs, and only after a click.** The row names what will run and where it comes from, for example "Runs Anthropic's installer from claude.ai". The output stays behind "Show details". A failure shows the last lines the program printed, with the command to copy as before. One runs at a time for a program, and the user can stop it. Both apply to the Environment on the Machine the app runs on; an Environment elsewhere keeps the Fixes the user takes.

**An Install runs the vendor's own installer, on macOS, and never needs an administrator password.**

- Claude Code and Codex: the vendor's script (`https://claude.ai/install.sh`, and `https://chatgpt.com/codex/install.sh` with `CODEX_NON_INTERACTIVE=1`), which puts the program in `~/.local/bin`. When Homebrew is found, its cask (`claude-code`, `codex`) is a second choice.
- `gh`: `brew install gh` when Homebrew is found, which is the install GitHub recommends. Without Homebrew, the daemon downloads GitHub's release archive for the Mac's chip, checks it against the release's checksums file, checks that the binary carries GitHub's Developer ID signature, and puts `gh` in `~/.local/bin`.
- git: `xcode-select --install` opens Apple's own dialog for the Command Line Tools, and the check passes by itself once the user has finished there.
- Pi keeps its documentation links. Linux keeps the Fixes the user takes, because each program has too many ways to be installed there (ADR 0050).

**A Sign-in starts the program's own sign-in and waits for it to end, on macOS and Linux.**

- Claude Code: ADR 0050's sign-in, now in both apps. `claude auth login --claudeai` is the button, and `--console` is a second choice.
- Codex: `codex login`, which opens the browser and is called back on localhost.
- `gh`: `gh auth login --hostname github.com --git-protocol https --web`. Without a terminal `gh` prints a one-time code and an address and opens nothing. The app opens the address and shows the code with a Copy button until `gh` reports that it is signed in.

**A code may go from the program to the user, never from the user to the program.** `gh`'s one-time code is typed on GitHub's page, so showing it puts nothing of ours inside the sign-in. The code Claude Code asks for when no browser opens travels the other way. Taking it would put the app in the middle of the login, which ADR 0050 and Anthropic's terms rule out, so that way stays the terminal's.

**After `gh` signs in, the daemon makes git usable with it.** It runs `gh auth setup-git`, which `gh auth login` does by default in a terminal and skips without one. It also sets git's `user.name` and `user.email` from the GitHub account when both are unset, with GitHub's noreply address as the email. Both write to the user's global git config. Without them a new user's first push and first commit fail.

**`~/.local/bin` joins the `PATH` of what the daemon starts.** Three of the programs land there, and a new Mac doesn't search it. The daemon adds it last, behind the user's own entries, for its own calls and for Sessions, terminals and scripts. It writes to no shell startup file.

**The mechanism is shared, and each app shows it in its own screens.** Ensemblr shows it in the Setup wizard, in Settings → Diagnostics and in Settings → Harnesses, which also names the account and offers "Sign in again". Concierge shows it on its Setup screen and in Settings → Diagnostics, for Claude Code and Codex; it uses neither git nor `gh`.

## Considered options

- **Keep "the app never runs a fix".** It is the safest rule to explain, and it sends the people this change is for to a terminal at first launch.
- **A terminal inside the wizard for every sign-in.** It would follow whatever a vendor changes. It also shows a program's raw output to someone who has never used a terminal, and Concierge has none to show.
- **A code field of our own for Claude Code.** The app would handle an authorization code, which ADR 0050 already refused.
- **Installing Homebrew for the user.** It needs an administrator password and several minutes, and it installs the Command Line Tools on the way.
- **`gh`'s `.pkg`.** GitHub ships it unsigned (cli/cli#9139), so Gatekeeper stops it, and installing it needs an administrator.
- **Homebrew's git.** Homebrew can't be installed without the Command Line Tools, which bring git, so a Mac with Homebrew already has one.
- **Writing `~/.local/bin` into the shell's startup files.** Codex's installer does that for itself. Doing it for the user changes files they own, to fix something only our daemon needs.
- **Installs and sign-ins on another Machine's Environment.** A browser sign-in calls back on localhost of the Machine that runs the program, so it can't finish from the Machine the user sits at. Left for later.
- **Codex's device-code sign-in.** It is a beta the user first has to switch on in ChatGPT's settings.
- **Sign out and Update buttons.** Left out of the first version.

## Consequences

- Phase 15's rule and the doc comment of `ensemblr-core`'s `setup` module change with this. ADR 0001's "Concierge doesn't install it" now holds only until the user asks. The follow-up ADR 0063 named, installing Claude Code from the Setup screen on macOS, is this.
- A `gh` installed from the archive doesn't update itself, and neither does a Homebrew cask; Claude Code's script install does. An Update for `gh` is a follow-up.
- The install commands, the page addresses and the lines `gh` prints belong to the vendors and change without notice. The live recipes run the real programs, a fake `gh` pins the printed lines in tests, and a Sign-in that can't read what it expects fails and offers the command to copy.
- Not checked when this was written: whether `claude install`, which Anthropic's script runs at its end, writes to shell startup files.
