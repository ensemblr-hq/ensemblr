## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = Welcome to Ensemblr
onboarding-title-harness = Choose an agent
onboarding-title-github = Set up GitHub
onboarding-title-linear = Connect Linear
onboarding-title-ready = Ready to start

# The sentence under a step's title.
onboarding-line-welcome = Each agent works in a Workspace of its own. How do you want to start?
onboarding-line-harness = Ensemblr drives the agent programs you already use. One installed and signed in is enough.
onboarding-line-github = Ensemblr uses git and gh to clone your repositories and open pull requests from a Workspace. Both need to be installed, and gh signed in.
onboarding-line-linear = Optional. Agents can read the issue they work on and move it along.
onboarding-line-ready = Here is what is set up. You can change any of it later in Settings.

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = Step { $number } of { $of }

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = { $resolved } of { $of } ready

# A start card's title.
onboarding-start-github = Open a GitHub Project
onboarding-start-folder = Open a Project
onboarding-start-new = Quick start

# The line under a start card's title.
onboarding-start-line-github = Clone one of your repositories, or any by its URL.
onboarding-start-line-folder = A checkout already on this computer, used where it is.
onboarding-start-line-new = A new private repository, created for you.

# Ready's primary button for the start picked.
onboarding-perform-github = Open a GitHub Project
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
# Why Continue is off on the GitHub step.
onboarding-blocked-github = Install git and gh, and sign in to GitHub, first.

# An agent card's pill: what its check says; keep it short.
onboarding-state-pending = Not checked yet
onboarding-state-running = Checking…
onboarding-state-passed = Ready

# What an agent card says when its program isn't there.
onboarding-no-program = Not found on PATH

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
onboarding-summary-github = GitHub
onboarding-summary-linear = Linear

# A resolved step in Ready's summary; $harness names the agent that is ready.
onboarding-done-harness = { $harness } is ready.
# GitHub step resolved, in Ready's summary.
onboarding-done-github = Signed in.
# Linear step resolved, in Ready's summary.
onboarding-done-linear = Connected.
# Any other step resolved, in Ready's summary.
onboarding-done-other = Set up.

# Ready's title while no agent can start yet.
onboarding-almost-ready = Almost ready

# What a missing step costs, in Ready's summary.
onboarding-consequence-agents = No agent can start until one is installed and signed in.
onboarding-consequence-pull-requests = Pull requests won't work until GitHub is signed in.
onboarding-consequence-issues = Workspaces won't link to Linear issues.

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = Open

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = Choose a secret store in Settings before connecting Linear.
