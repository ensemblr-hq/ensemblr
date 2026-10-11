# The daemon checks Claude Code's setup, and the setup screen helps sign in

Concierge needs the user's `claude` installed and signed in (ADR 0001). Until now a missing or signed-out `claude` showed up only as a notice in the Main window, and a daemon that started before Claude Code was installed couldn't run a Task until someone restarted it. THE-268 adds a setup screen that checks both and helps fix what's missing, and Settings' Diagnostics shows the same results. Three parts needed decisions: who runs the checks, how a daemon that started without `claude` takes in a new install, and how far Concierge can go in signing someone in without breaking ADR 0001.

## Decision

**The daemon checks, and one answer carries everything.** `Request::CheckClaude` now answers with a `ClaudeCheck`: the overall `ClaudeStatus` as before, the program, its version, the oldest version Concierge supports and whether this one is older, the account it is signed in as, the sign-in the daemon started, and whether the daemon is restarting to use a `claude` it just found. `Diagnostics.claude` is the same `ClaudeCheck`, which replaces `ClaudeInstall`. In Diagnostics the daemon leaves out the account's email and organization, because the report goes into bug reports; how Claude Code signs in and its plan stay. The words for it (the plan, "an API key from `ANTHROPIC_API_KEY`", "Amazon Bedrock", "2.1.250, older than 2.1.290") live in `concierge_client::claude`, next to the report, so both UIs and `concierge diagnostics` say the same thing.

**Signed in means whatever `claude auth status --json` says.** `concierge-claude` reads `loggedIn`, `authMethod`, `apiProvider`, `apiKeySource`, `email`, `orgName` and `subscriptionType`, as Claude Code 2.1.296 prints them. A claude.ai login, an API key, and Amazon Bedrock or Google Vertex AI (`authMethod: third_party`) all count as signed in. Concierge still never reads the credentials.

**Installed means found the way the daemon already looks.** That is the login shell's `PATH` (ADR 0013), then this process's own, then the usual install directories, which already include `~/.local/bin`, `/opt/homebrew/bin` and `/usr/local/bin`.

**Recent enough is a warning, not a gate.** `OLDEST_SUPPORTED` is the first release in `TESTED_VERSIONS`, 2.1.290. An older `claude` is reported as outdated and offered an update, and Tasks still run with it. A newer one that wasn't tested is supported, as before.

**A daemon that started without `claude` looks for it again, and restarts once it finds one.** Each check runs the same search as the start did. When it finds a `claude`, the daemon answers for that program with `restarting: true` and asks itself for a restart when idle (ADR 0025). No Task can be working without `claude`, so the restart happens within half a second, and the clients reconnect by themselves. `Config::with_claude_search` says how to search: `LoginShell` in the binary, `Off` by default so a test daemon never finds the `claude` of the machine it runs on, and `At(path)` for tests.

**Signing in starts Claude Code's own sign-in and nothing more.** `Request::SignInClaude { method }` makes the daemon run the unmodified `claude auth login --claudeai` (a Claude subscription) or `--console` (the Anthropic Console), with the login shell's environment. Claude Code opens the browser on Anthropic's page, which calls Claude Code back on localhost, and Claude Code stores what it gets. The daemon only waits for the process to end: `CheckClaude` reports it as waiting, then as failed with the last lines it printed, or as signed in. One sign-in runs at a time, a new one replaces it, `Request::CancelSignIn` stops it, and it gives up after 15 minutes. It is refused while a Computer use session runs, since Claude's pointer could otherwise sign every Task in to another account. This is the step ADR 0001 left to the user. It stays within ADR 0001: the user signs in to the unmodified binary themselves, and Concierge never sees a code or a token.

**The paste-a-code way is the terminal's.** When the browser can't open, `claude auth login` prints a link to a page that shows a code and waits for the code on its standard input. Concierge doesn't take that code from the user and pass it on, because that would put Concierge in the middle of the login. The daemon gives `claude auth login` a standard input that stays open and empty, so the prompt waits for the browser like the rest, and the setup screen shows `claude auth login` for the user to run in a terminal instead.

**The Linux UI's setup screen gates only what can't work.** It replaces the Main window's sidebar and open Task while the check says `Missing` or `LoggedOut`, or while the daemon restarts to use a `claude` it found, and it never shows before the first check answers. An `Unknown` status and an outdated version stay notices, so a slow or broken probe doesn't lock the user out of their history. The screen checks again on "Check again", when the window is focused, and every 5 seconds while it shows, and it moves on by itself. On Linux it installs nothing: there are too many ways to install Claude Code, so it links to the setup guide.

## Considered options

- **Swap the daemon's `claude` while it runs.** The login shell's environment, the sandbox's search for `bwrap`, the terminal client and the warm spare are all set up from the `claude` the daemon starts with. Making each of them follow a new one is a lot of new state for something that happens once per install. A restart sets them up the one way they already are.
- **Take the code in the UI and pass it to `claude auth login`.** It would make sign-in work without a browser on the daemon's side, but Concierge would handle an authorization code, which ADR 0001 and Anthropic's terms rule out.
- **Open a terminal with the command in it.** Linux has no portable way to open "the" terminal, and the command is one line the user can copy.
- **Run the installer or `claude update` on Linux.** Claude Code comes from the native installer, apt, dnf, apk, npm or Nix, and only the native installer updates itself. Linking to the guide is honest about that.
- **Block Tasks on an outdated `claude`.** An older release may still work, and refusing it would lock the user out over a version number alone.

## Consequences

- `PROTOCOL_VERSION` is 17. `ClaudeInstall` is gone, and `Response::Claude` carries a `check`.
- The macOS app gets the rest of THE-268 in phase 15: "Install with Homebrew" (`brew install --cask claude-code`), the native installer (`curl -fsSL https://claude.ai/install.sh | bash`) after the user confirms the command, its output streamed into the screen, and `claude update` or `brew upgrade claude-code` for an outdated `claude`.
- A `claude auth login` the user abandons holds its localhost port until it gives up after 15 minutes or the daemon stops.
- A daemon that isn't run by a service manager exits when it finds `claude` and stays gone, as ADR 0025 already says of any restart.
