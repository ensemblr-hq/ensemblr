# Concierge is ready when one Harness is

Amended by ADR 0325: a Codex or Muse Code too old to start a Task isn't ready.

Concierge needed Claude Code. Its Setup screen kept the Main window closed until `claude` was installed and signed in (ADR 0001, ADR 0050), and Codex and Pi were optional Harnesses that showed only in Settings → Diagnostics. Since ADR 0087 and ADR 0089 a Task runs on any of the three, and Ensemblr already asks for only one (ADR 0110). With ADR 0199 the Setup screen can install Codex and sign in to it, so someone with a ChatGPT plan and no Claude plan has no reason to be kept out.

## Decision

**The Setup screen shows while no Harness is ready.** One ready Harness opens the Main window, whether it is Claude Code, Codex or Pi. The screen offers Claude Code and Codex side by side, each with its Install and its Sign-in (ADR 0199), and a line that points to Pi's documentation. A Harness whose check couldn't run still gives only a notice, as in ADR 0050: the screen shows when every Harness is known to be missing or signed out. A second Harness that is installed and signed out doesn't bring the screen back. Settings → Diagnostics shows it.

**A Task starts on the default Harness from Settings when it is ready, and on the first ready one otherwise.** The app already chooses this way. The daemon now does too, for a Task from the CLI or the Ensemblr Bridge that names no Harness. An Automation Run starts the same way, and an Automation's definition gains no Harness of its own.

**What only Claude Code can do says so.** On a Machine without Claude Code, the Browser control Grant and Claude Code's own MCP servers as Connectors show disabled with the reason, as Browser control already does. The warm spare stays off.

## Considered options

- **Keep Claude Code required and add Codex as an extra on the Setup screen.** Someone with only Codex would be offered an Install and a Sign-in that open nothing.
- **Count only Claude Code and Codex.** A Machine with only Pi can run Tasks, and Ensemblr counts it.
- **A Harness saved on each Automation.** It needs a picker and a change to a definition that travels between Machines, and a Run would still fail on a Machine without that Harness.
- **Automations on Claude Code only.** A Codex-only Machine would lose a whole feature that has no tie to Claude Code.
- **Hide what only Claude Code can do.** The user couldn't learn that installing Claude Code would bring it.

## Consequences

- ADR 0001's "Claude Code is a prerequisite" becomes "a Harness is a prerequisite". The rest of ADR 0001 stands: the user's own program and login, and no credential read, stored or proxied. ADR 0050's checks, its restart once a program is found and its sign-in stand, and now cover Codex; only its gate changes.
- The daemon takes the login shell's `PATH` from Claude Code's location today, for the sandbox's view of the user's programs, for Hosted programs and for the search for `bwrap`. It has to come from whichever Harness was found.
- Two things need a live check before code depends on them: a Codex Task below Full access on a Machine without `claude`, and whether Computer use reaches a Codex Task.
- An Automation that syncs to another Machine runs there on what that Machine has ready.
