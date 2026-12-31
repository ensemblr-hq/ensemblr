## Install and Sign-in fixes: their buttons, the line under them, what a run in progress says and how a failure reads.

# The main button of an Install. Keep it short.
fixes-install = Install

# The main button of an install, when the program is there but too old.
fixes-update = Update
# The main button of a Sign-in. Keep it short.
fixes-sign-in = Sign in
# The main button of a Sign-in the user already has. Keep it short.
fixes-sign-in-again = Sign in again
# The button of Claude Code's second way to sign in: an Anthropic Console account.
fixes-use-console = Use a Console account
# Ends a run. Keep it short.
fixes-stop = Stop
# Starts a failed run again. Keep it short.
fixes-try-again = Try again
# Clears a failed run. Keep it short.
fixes-dismiss = Dismiss
# Opens the page the code goes to. Keep it short.
fixes-open-page = Open page
# Under a failure's last lines; a command in a terminal follows.
fixes-run-yourself = Or run it in a terminal:
# Over a code to type on a page; the code follows.
fixes-code-head = Enter this code on the page:
# The empty output of a run that printed nothing yet.
fixes-no-output = Nothing printed yet.
# The account a Harness is signed in as. $account is its name.
fixes-signed-in-as = Signed in as { $account }

# The button of a way that isn't the first. $from names the package manager or the place the daemon uses.
fixes-use-from = Use { $from }

# What a run says while it goes on: Git's installer is open in a window.
fixes-working-git-installer = Waiting for the macOS installer. Finish it in the window that opened.
# What an install run says while it goes on.
fixes-working-installing = Installing…
# What an update of a program that is too old says while it goes on.
fixes-working-updating = Updating…
# What a sign-in run says before the browser opens.
fixes-working-starting-sign-in = Starting the sign-in…
# What a sign-in run says while it waits for the browser.
fixes-working-finish-signing-in = Finish signing in in your browser.
# The same, for a named program. $name is the Harness's name, GitHub or GitLab.
fixes-working-finish-signing-in-to = Finish signing in to { $name } in your browser.

# The line under a way's buttons: Git's install opens Apple's installer.
fixes-says-install-git = Opens Apple's installer for the Command Line Tools
# The line under a way's buttons: a forge's CLI through Homebrew. $forge is the forge: github, gitlab or other.
fixes-says-install-forge-homebrew = { $forge ->
    [gitlab] Runs Homebrew's glab formula
   *[other] Runs Homebrew's gh formula
}
# The line under a way's buttons: a forge's CLI from its releases. $forge is the forge: github, gitlab or other.
fixes-says-install-forge = { $forge ->
    [gitlab] Downloads glab from GitLab's releases and checks its signature
   *[other] Downloads gh from GitHub's releases and checks its signature
}
# The line under a way's buttons: a Harness through Homebrew. $cask is the cask's name.
fixes-says-install-harness-homebrew = Runs Homebrew's { $cask } cask
# The line under a way's buttons: Codex's own installer.
fixes-says-install-codex = Runs OpenAI's installer from chatgpt.com
# What Install does for Muse Code: whose installer it runs, and from where.
fixes-says-install-muse = Runs Meta's installer from dev.meta.ai
# The line under a way's buttons: Claude Code's own installer.
fixes-says-install-claude-code = Runs Anthropic's installer from claude.ai
# The line under a way's buttons: another Harness's own installer. $harness is its name.
fixes-says-install-harness = Runs { $harness }'s installer
# The line under a way's buttons: a forge's CLI sign-in. $forge is the forge: github, gitlab or other.
fixes-says-sign-in-forge = { $forge ->
    [gitlab] Opens the GitLab CLI's sign-in in your browser
   *[other] Opens the GitHub CLI's sign-in in your browser
}
# The line under a way's buttons: Claude Code's Console sign-in.
fixes-says-sign-in-console = Uses an Anthropic Console account, not a subscription
# The line under a way's buttons: a Harness's sign-in. $harness is its name.
fixes-says-sign-in-harness = Opens { $harness }'s sign-in in your browser

# What Sign in does for Muse Code: a code shows here, and the user enters it on Meta's page.
fixes-says-sign-in-muse = Shows a code to enter on Meta's page

# The line over one GitLab host's sign-in command in Setup. $host is the host, such as gitlab.com.
fixes-sign-in-host = Sign in to { $host }
# The tooltip of Run in a terminal on a GitLab host's sign-in: glab asks how to sign in there, so Ensemblr never sees the token.
fixes-says-sign-in-terminal = Opens a terminal with glab's sign-in typed in. You pick the browser, a code or a token there.
# Under a GitLab sign-in command while no Workspace is open to run it in.
fixes-terminal-needs-workspace = Copy the command and run it in your own terminal, or open a Workspace on this computer to run it here.
