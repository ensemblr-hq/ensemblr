## Setup: the cards for Claude Code, Codex and Muse Code, installing and signing in, and Computer use's prompt and overlay.

# Status on a harness card: found, but Concierge has to restart to check it.
setup-status-found = Found

# Status on a harness card.
setup-status-not-installed = Not installed

# Setup status: the program is there, but too old to run a Task.
setup-status-too-old = Too old

# Status on a harness card.
setup-status-not-signed-in = Not signed in

# Status on a harness card.
setup-status-signed-in = Signed in

# Status on a harness card when the check couldn't tell.
setup-status-unknown = Unknown

# Detail under the Found status.
setup-detail-checks-after-restart = Checks once Concierge has restarted

# Detail on a harness card. $version is a version number such as 2.1.296.
setup-detail-version = Version { $version }

# The version of a program too old to run a Task, and the oldest one that can.
setup-detail-too-old = Version { $version }. Concierge needs { $oldest } or later.

# Shown while an install runs. $harness is Claude Code, Codex or Muse Code.
setup-fix-installing = Installing { $harness }…

# Shown while an install brings a program that is too old up to date. $harness is Claude Code, Codex or Muse Code.
setup-fix-updating = Updating { $harness }…

# Shown while signing in happens in the browser.
setup-fix-finish-signing-in = Finish signing in in your browser.

# Shown for a moment while a sign-in with a code asks for that code.
setup-fix-getting-code = Getting a sign-in code…

# Over the one-time code of a sign-in. The page opens with the button under it.
setup-fix-enter-code = Enter this code on the page:

# Button that opens the page that takes the code, in the browser.
setup-fix-open-page = Open page

# Headline when an install failed.
setup-fix-install-failed = The install didn't finish.

# Primary install button.
setup-fix-install = Install

# Primary install button when the program is there but too old.
setup-fix-update = Update

# Second install button. It says only how it differs from the first.
setup-fix-use-homebrew = Use Homebrew

# Button, second choice beside Update for a Muse Code that Homebrew installed: runs the vendor's installer instead.
setup-fix-use-meta-installer = Use Meta's installer

# The same button for a Codex that Homebrew installed.
setup-fix-use-openai-installer = Use OpenAI's installer

# Under Claude Code's install button: whose installer runs and where it comes from.
setup-fix-says-install-claude-code = Runs Anthropic's installer from claude.ai

# Under Codex's install button.
setup-fix-says-install-codex = Runs OpenAI's installer from chatgpt.com

# Under Muse Code's install button.
setup-fix-says-install-muse = Runs Meta's installer from dev.meta.ai

# Tooltip of the Homebrew button. $cask is the cask it installs.
setup-fix-says-install-homebrew = Runs Homebrew's { $cask } cask

# Under a sign-in button. $harness is Claude Code or Codex.
setup-fix-says-sign-in-harness = Opens { $harness }'s sign-in in your browser

# Under Muse Code's sign-in button.
setup-fix-says-sign-in-muse = Shows a code to enter on Meta's page

# Where no install button is offered. $harness is Claude Code, Codex or Muse Code.
setup-fix-guide = There are several ways to install { $harness }. Follow the guide, and Concierge carries on once it's installed.

# The same when the program is there but too old. $harness is its name.
setup-fix-guide-update = Update { $harness } the way you installed it. The guide lists the ways, and Concierge carries on once it's updated.

# Button that opens the setup guide in the browser.
setup-fix-open-guide = Open the setup guide

# Primary sign-in button.
setup-fix-sign-in = Sign in

# Second sign-in button for Claude Code.
setup-fix-use-console = Use a Console account

# Tooltip on that button.
setup-fix-use-console-tip = Uses an Anthropic Console account, not a subscription

# Headline when signing in failed.
setup-fix-sign-in-failed = Sign-in didn't finish. Try again.

# Button that stops a running install.
setup-fix-stop = Stop

# Button that cancels a running sign-in.
setup-fix-cancel = Cancel

# Button that closes the output of a run.
setup-fix-hide-details = Hide details

# Button that opens the output of a run.
setup-fix-show-details = Show details

# Under a sign-in that runs in the browser. The command shows below it.
setup-fix-browser-didnt-open = Browser didn't open? Run this in a terminal instead:

# Over the command of a failed run.
setup-fix-or-run-in-terminal = Or run it in a terminal:

# Shown in an output box with no lines.
setup-fix-nothing-printed = Nothing printed yet.

# The keys that stop Computer use on Linux, before the desktop names its own. Shown inside a sentence.
setup-kill-switch-default-linux = Ctrl+Alt+Shift+Esc unless you changed it

# The keys that stop Computer use on macOS. Shown inside a sentence.
setup-kill-switch-default-macos = Control-Option-Shift-Escape

# Title of the Computer use consent prompt. $agent is Claude or Codex.
setup-computer-use-question = Let { $agent } use your computer?

# Body of the consent prompt. $title is the Task's title, $agent is Claude or Codex.
setup-computer-use-body = “{ $title }” wants Computer use. Until this turn ends, { $agent } sees your screen and moves the pointer, clicks and types in your apps.

# The overlay's line while Computer use runs. $agent is Claude or Codex, $title the Task's title.
setup-computer-use-overlay-line = { $agent } is using your computer for “{ $title }”

# Under the consent prompt. $kill_switch names the keys that stop it.
setup-computer-use-bar-note = A bar stays at the top of the screen the whole time. Its Stop button ends it, and so does { $kill_switch }.

# Button on the consent prompt.
setup-computer-use-deny = Don't allow

# Button on the consent prompt.
setup-computer-use-allow = Allow for this turn

# Hint on the overlay. $kill_switch names the keys that stop it.
setup-computer-use-overlay-hint = Stop ends it, and so does { $kill_switch }.

# Button on the overlay that stops Computer use. Keep it short.
setup-computer-use-stop = Stop
