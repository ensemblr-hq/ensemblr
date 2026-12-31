## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = Welcome to Ensemblr
onboarding-title-harness = Choose an agent
onboarding-title-forge = Connect a forge
onboarding-title-linear = Trackers
onboarding-title-ready = Ready to start

# The sentence under a step's title.
onboarding-line-welcome = Each agent works in a Workspace of its own. How do you want to start?
onboarding-line-harness = Ensemblr drives the agent programs you already use. One installed and signed in is enough.
onboarding-line-forge = Ensemblr uses git, plus gh for GitHub or glab for GitLab, to clone your repositories and open pull or merge requests from a Workspace. One forge installed and signed in is enough.
onboarding-line-linear = Connect Linear or Kaneo to work on issues. You can do this later.
onboarding-line-ready = Here is what is set up. You can change any of it later in Settings.

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = Step { $number } of { $of }

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = { $resolved } of { $of } ready

# A start card's title.
onboarding-start-remote = Clone a Project
onboarding-start-folder = Open a Project
onboarding-start-new = Quick start

# The line under a start card's title.
onboarding-start-line-remote = From GitHub, GitLab or any git URL.
onboarding-start-line-folder = A checkout already on this computer, used where it is.
onboarding-start-line-new = A new private repository, created for you.

# Ready's primary button for the start picked.
onboarding-perform-remote = Clone a Project
onboarding-perform-folder = Open a folder
onboarding-perform-new = Create a Project

# Ready's primary button when no start was picked: finishes the wizard.
onboarding-open-ensemblr = Open Ensemblr

# Footer button: goes back a step.
onboarding-back = Back
# Footer button: defers a step.
onboarding-later = Do this later
# Footer button: runs the checks again.
onboarding-check-again = Check again
# Footer button: goes on.
onboarding-continue = Continue
# Welcome's one way out: finishes the wizard at once, leaving every step. Settings opens it again.
onboarding-skip = Skip for now

# Why Continue is off on the agent step. Sits beside "Do this later".
onboarding-blocked-harness = Get one agent ready first.
# Why Continue is off on the forge step.
onboarding-blocked-forge = Install git, then install gh or glab and sign in, first.

# An agent card's pill: what its check says; keep it short.
onboarding-state-pending = Not checked yet
onboarding-state-running = Checking…
onboarding-state-passed = Ready

# What an agent card says when its program isn't there.
onboarding-no-program = Not found on PATH

# A line on Muse Code's card. Settings and Harnesses are the names of the window and its pane.
onboarding-muse-training = On a subscription, Meta may train on what you send. Turn it off in Settings, Harnesses.

# A fix's button; keep it short. Copy puts a command on the clipboard.
onboarding-fix-copy = Copy
onboarding-fix-open-guide = Open guide
onboarding-fix-open-settings = Open settings
onboarding-fix-open-file = Open file

# Linear's row name on its step.
onboarding-linear = Linear
# What a disconnected Linear row says.
onboarding-linear-later = Connect now, or do it later in Settings.
# Linear, connected.
onboarding-connected = Connected
# Linear, not connected.
onboarding-not-connected = Not connected

# A gated step's name in Ready's summary.
onboarding-summary-harness = An agent
onboarding-summary-forge = A forge
onboarding-summary-linear = Trackers

# A resolved step in Ready's summary; $harness names the agent that is ready.
onboarding-done-harness = { $harness } is ready.
# Forge step resolved, in Ready's summary. $forge is the forge that is ready: github, gitlab, or other when both.
onboarding-done-forge = { $forge ->
    [github] GitHub is ready.
    [gitlab] GitLab is ready.
   *[other] GitHub and GitLab are ready.
}
# Linear step resolved, in Ready's summary.
onboarding-done-linear = Connected.
# Any other step resolved, in Ready's summary.
onboarding-done-other = Set up.

# Ready's title while no agent can start yet.
onboarding-almost-ready = Almost ready

# What a missing step costs, in Ready's summary.
onboarding-consequence-agents = No agent can start until one is installed and signed in.
onboarding-consequence-pull-requests = Pull and merge requests won't work until gh or glab is installed and signed in.
onboarding-consequence-issues = Workspaces won't link to Linear or Kaneo issues.

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = Open

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = Choose a secret store in Settings before connecting Linear.

# The forge step's button that opens a forge the user doesn't use, to set it up on purpose. $forge is github, gitlab or other.
onboarding-forge-set-up-too = { $forge ->
    [github] Set up GitHub too
    [gitlab] Set up GitLab too
   *[other] Set up another forge too
}
