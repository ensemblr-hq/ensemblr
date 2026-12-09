## The timeline's rows, cards, notices and every failure's sentence and next step.

# A thinking block still being written.
chat-timeline-thinking = Thinking

# The working row, while the turn writes its answer.
chat-timeline-writing = Writing

# The working row, while a call's input is being written.
chat-timeline-preparing = Preparing a tool call

# The working row, while a call of its kind runs.
chat-timeline-running-command = Running a command

# See [`RUNNING_COMMAND`].
chat-timeline-reading = Reading

# See [`RUNNING_COMMAND`].
chat-timeline-editing = Editing

# See [`RUNNING_COMMAND`].
chat-timeline-searching = Searching

# See [`RUNNING_COMMAND`].
chat-timeline-on-the-web = Searching the web

# See [`RUNNING_COMMAND`].
chat-timeline-subagent-at-work = A Subagent is at work

# The working row, when nothing says more.
chat-timeline-working = Working

# A prompt's menu item and button.
chat-timeline-branch = Branch from Here

# The right click menu's items.
chat-timeline-copy = Copy

chat-timeline-select-all = Select All

# Under a prompt sent into a running turn.
chat-timeline-steered = Sent while the agent worked

# An open Subagent card with nothing to show yet.
chat-timeline-nothing-yet = No result yet.

# An open Subagent card that was stopped before it reported.
chat-timeline-stopped-early = Stopped before it reported anything.

# Questions that wait.
chat-timeline-waiting-answer = Waiting for your answer

# A permission request the Harness withdrew.
chat-timeline-withdrawn = Withdrawn

# A Question left unanswered.
chat-timeline-no-answer = No answer

# An interrupted turn, as a notice.
chat-timeline-you-stopped = You stopped the turn

# The timeline, to a screen reader.
chat-timeline-timeline = Timeline

# How the user answered a permission request. Case: ApprovalAnswer::Allow
chat-timeline-answered-allowed = Allowed

# How the user answered a permission request. Case: ApprovalAnswer::AllowForSession
chat-timeline-answered-allowed-for-this-session = Allowed for this Session

# How the user answered a permission request. Case: ApprovalAnswer::Deny
chat-timeline-answered-denied = Denied

# What a notice says. Case: SessionNotice::Compacted
chat-timeline-notice-context-compacted = Context compacted

# What a notice says. Case: SessionNotice::SteerQueued
chat-timeline-notice-your-message-waits-in = Your message waits in the queue: the turn couldn't take it

# What a notice says. Case: SessionNotice::PlanSubmitted
chat-timeline-notice-plan-submitted-for-your = Plan submitted for your review

# What a notice says. Case: SessionNotice::CheckpointFailed
chat-timeline-notice-this-turn-has-no = This turn has no checkpoint: it couldn't be recorded

# What a notice says. Case: SessionNotice::CheckpointRestored
chat-timeline-notice-files-restored-to-an = Files restored to an earlier checkpoint

# What a notice says. Case: SessionNotice::LinkedDirectoriesApplied
chat-timeline-notice-linked-directories-updated = Linked directories updated

# What a command's output is headed when the Harness names no command.
chat-timeline-command-output = Command output

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, _, _, true)
chat-timeline-mode-change-switched-to-plan-mode = Switched to Plan Mode · AFK off

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, ..)
chat-timeline-mode-change-switched-to-plan-mode-2 = Switched to Plan Mode

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, true, _)
chat-timeline-mode-change-switched-to-afk-plan = Switched to AFK · Plan Mode off

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, ..)
chat-timeline-mode-change-switched-to-afk = Switched to AFK

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, true, _)
chat-timeline-mode-change-plan-mode-off = Plan Mode off

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, true)
chat-timeline-mode-change-afk-off = AFK off

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, false)
chat-timeline-mode-change-plan-mode-and-afk = Plan Mode and AFK off

# The Session's Harness by name, once its summary came. Case: agent.map_or
chat-timeline-agent-name-the-agent = The agent

# The Continue at reset switch's tooltip.
chat-timeline-continue-at-reset-tip = Sends Continue by itself half a minute after the limit resets. Sending anything first turns it off.

# A recovery's button. Case: Recovery::Retry
chat-timeline-recovery-retry = Retry

# A recovery's button. Case: Recovery::EditPrompt
chat-timeline-recovery-edit-prompt = Edit prompt

# A recovery's button. Case: Recovery::ChangePermissionMode
chat-timeline-recovery-change-permission-mode = Change permission mode

# A recovery's button. Case: Recovery::SignIn
chat-timeline-recovery-sign-in = Sign in

# A recovery's button. Case: Recovery::SwitchModel
chat-timeline-recovery-switch-model = Switch model

# A recovery's button. Case: Recovery::NewSession
chat-timeline-recovery-new-session = New Session

# A recovery's button. Case: Recovery::StatusPage
chat-timeline-recovery-open-status-page = Open status page

# A recovery's button. Case: Recovery::OpenDiagnostics
chat-timeline-recovery-open-diagnostics = Open diagnostics

# A recovery's button. Case: Recovery::OpenSetup
chat-timeline-recovery-open-setup = Open Setup

# A recovery's button. Case: Recovery::OpenConnectors
chat-timeline-recovery-open-connectors = Open Connectors

# A recovery's button. Case: Recovery::Restart
chat-timeline-recovery-restart = Restart

# A recovery's button. Case: Recovery::TurnOffPlanMode
chat-timeline-recovery-turn-plan-mode-off = Turn Plan Mode off

# A recovery's button. Case: Recovery::TurnOffAfk
chat-timeline-recovery-turn-afk-off = Turn AFK off

# The Continue button's label while a Continue at reset is armed.
chat-timeline-continue-now = Continue now

# The empty tab's second line, before the branch it works on.
chat-timeline-works-on = Works on branch

# The empty tab when no Harness can take a message.
chat-timeline-no-agent = No agent is ready: install one and sign in.

# Why the user is asked. Case: AskReason::ApprovalRequired
chat-timeline-why-this-workspace-asks-before = This Workspace asks before a tool writes.

# Why the user is asked. Case: AskReason::OutsideWorkspace
chat-timeline-why-it-would-write-outside = It would write outside the Workspace.

# Why the user is asked. Case: AskReason::ConnectorAskFirst
chat-timeline-why-you-set-this-connector = You set this Connector to Ask first.

# The approval card's buttons.
chat-timeline-allow = Allow

chat-timeline-allow-for-session = Allow for this Session

chat-timeline-deny = Deny

# Under a Question that takes several options.
chat-timeline-pick-several = Pick as many as you like

# The field under the options.
chat-timeline-something-else = Something else…

# Opens the note.
chat-timeline-add-note = Add a note

# The question card's buttons.
chat-timeline-decline = Decline

chat-timeline-back = Back

# The last step's tab.
chat-timeline-review = Review

# After a first Esc.
chat-timeline-esc-again = Press Esc again to decline

# The answers didn't reach the agent.
chat-timeline-not-sent = Couldn't send your answers. Try again.

# An approval's answer didn't reach the agent.
chat-timeline-approval-not-sent = Couldn't send your answer. Choose again.

# What the button that goes on says. Case: Next::Question
chat-timeline-next-next = Next

# What the button that goes on says. Case: Next::Review
chat-timeline-next-review = Review

# What the button that goes on says. Case: Next::SendOne
chat-timeline-next-send-answer = Send answer

# What the button that goes on says. Case: Next::SendAll
chat-timeline-next-send-answers = Send answers

# What Enter does, in a key hint. Case: Next::Question
chat-timeline-enter-hint-next = next

# What Enter does, in a key hint. Case: Next::Review
chat-timeline-enter-hint-review = review

# What Enter does, in a key hint. Case: Next::SendOne | Next::SendAll
chat-timeline-enter-hint-send = send

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-it-didn-t-say = It didn't say when the limit resets. Check the plan and billing.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-check-the-plan-and = Check the plan and billing, then continue.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-change-the-prompt-and = Change the prompt and send it again.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-sends-the-prompt = Retry sends the prompt again.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-the-provider-says-why = The provider says why under Details. Retry once it's cleared.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-in-a-moment = Retry in a moment.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-switch-to-another-model = Switch to another model, then retry.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-shorten-the-prompt-or = Shorten the prompt, or start a new Session.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-picks-up-where = Continue picks up where it stopped, or edit the prompt.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-carries-on-or = Continue carries on, or retry sends the prompt again.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-run-pi-in-a = Run pi in a terminal, type /login, then retry.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-sign-in-then-retry = Sign in, then retry.

# The working row, while an MCP server's tool runs. $server is the server's name.
chat-timeline-using = Using { $server }
# Why a test run failed. $count is how many tests.
chat-timeline-tests-failed = { $count ->
    [one] { $count } test failed
   *[other] { $count } tests failed
}

# The head of a panel of Questions the user left unanswered. $total is how many.
chat-timeline-questions-left = { $total ->
    [one] You left { $total } question unanswered
   *[other] You left { $total } questions unanswered
}
# The head of a panel of Questions the user answered.
chat-timeline-questions-answered = { $total ->
    [one] You answered { $total } question
   *[other] You answered { $total } questions
}
# The head of a panel of Questions with some answered. $answered of $total.
chat-timeline-questions-answered-of = { $total ->
    [one] You answered { $answered } of { $total } question
   *[other] You answered { $answered } of { $total } questions
}
# The head of a panel of Questions the user dismissed.
chat-timeline-questions-dismissed = { $total ->
    [one] You dismissed { $total } question
   *[other] You dismissed { $total } questions
}
# The head of a panel of Questions the agent withdrew.
chat-timeline-questions-withdrawn = { $total ->
    [one] { $total } question withdrawn
   *[other] { $total } questions withdrawn
}

# A notice: compacting the conversation failed.
chat-timeline-compaction-failed = Compacting the conversation failed
# A notice: a Connector failed to start. $name is the Connector.
chat-timeline-connector-failed = The { $name } Connector failed to start
# A notice: a Connector needs a sign-in. $name is the Connector.
chat-timeline-connector-needs-sign-in = The { $name } Connector needs you to sign in
# A Harness warning's headline by where it came from.
chat-timeline-warning-hook = A hook reported a problem
chat-timeline-warning-extension = An extension reported a problem
chat-timeline-warning-config = Configuration warning
chat-timeline-warning-harness = The agent warned
# A Harness warning with a name. $what is the headline, $name what it names.
chat-timeline-warning-named = { $what }: { $name }

# The one notice for two or more Connectors that failed to start. $count is how many.
chat-timeline-connectors-failed = { $count } Connectors failed to start
# The one notice for two or more Connectors that need a sign-in. $count is how many.
chat-timeline-connectors-sign-in = { $count } Connectors need you to sign in
# The one notice for Connectors down for both reasons. $total are down, $sign_in need a sign-in, $failed failed to start.
chat-timeline-connectors-both = { $total } Connectors are down: { $sign_in } { $sign_in ->
    [one] needs
   *[other] need
} you to sign in, { $failed } failed to start
# One Connector's line in the notice's Details. $name is the Connector.
chat-timeline-connector-line-sign-in = { $name } (needs you to sign in)
chat-timeline-connector-line-failed = { $name } (failed to start)

# A goal notice. $objective is the goal.
chat-timeline-goal-set = Goal set: { $objective }
chat-timeline-goal-cleared = Goal cleared
chat-timeline-goal-reached = Goal reached
chat-timeline-goal-paused = Goal paused
chat-timeline-goal-resumed = Goal resumed

# What a kind of background work is called, lowercase, inside a sentence.
chat-timeline-kind-subagent = sub-agent
chat-timeline-kind-shell = shell command
chat-timeline-kind-monitor = monitor
chat-timeline-kind-workflow = workflow
chat-timeline-kind-mcp-task = MCP task
# A kind of background work the app doesn't know. $name is what the Harness called it.
chat-timeline-kind-other = task ({ $name })
# The line of background work that started, by kind.
chat-timeline-started-subagent = Started a sub-agent
chat-timeline-started-shell = Started a shell command
chat-timeline-started-monitor = Started a monitor
chat-timeline-started-workflow = Started a workflow
chat-timeline-started-mcp-task = Started an MCP task
# The line of background work of an unknown kind that started. $name is what the Harness called it.
chat-timeline-started-other = Started a task ({ $name })
# How a background task ended, lowercase, after its kind.
chat-timeline-outcome-completed = completed
chat-timeline-outcome-stopped = stopped
chat-timeline-outcome-failed = failed
chat-timeline-outcome-replaced = was replaced
# The line of background work that ended. $kind is its kind and $outcome how it ended, as words.
chat-timeline-background-ended = The { $kind } { $outcome }

# A failed turn's sentence. $agent is the Session's Harness, or "The agent" when unknown.
chat-timeline-failure-rate-limit = { $agent } hit its plan's rate limit.
chat-timeline-failure-billing = The provider account can't pay for this turn.
chat-timeline-failure-refusal = The model declined to answer.
# $status is the exit status of its process.
chat-timeline-failure-crash-status = { $agent } stopped: its process exited with status { $status }.
chat-timeline-failure-crash-killed = { $agent } stopped: its process was killed.
chat-timeline-failure-disconnected = { $agent } lost its connection to the provider.
chat-timeline-failure-not-signed-in = { $agent } isn't signed in.
chat-timeline-failure-other = The turn failed.
chat-timeline-failure-account-blocked = { $agent }'s provider blocked this account.
chat-timeline-failure-provider-unavailable = { $agent }'s provider is unavailable.
chat-timeline-failure-invalid-request = The provider rejected the request.
chat-timeline-failure-model-unavailable = The model isn't available to this account.
chat-timeline-failure-context-full = The conversation no longer fits the model's context window.
# The sentence for a turn that hit a limit.
chat-timeline-limit-output = The model hit its limit on output for this turn.
chat-timeline-limit-turns = { $agent } hit its limit on turns.
chat-timeline-limit-spend = { $agent } hit its spend limit for this turn.
chat-timeline-limit-attempts = { $agent } ran out of attempts.
# The sentence for a turn that was cancelled.
chat-timeline-cancelled-harness = { $agent } cancelled the turn.
chat-timeline-cancelled-hook = A hook stopped the turn.
# The second line of a rate-limit row whose reset has passed. $time is a clock time.
chat-timeline-reset-passed = It reset at { $time }.

# A tool call the daemon refused without asking, and why. $tool is the tool.
chat-timeline-refused-read-only = { $tool } was refused: this Workspace is Read only.
chat-timeline-refused-plan-mode = { $tool } was refused: Plan Mode was on, and it only reads.
chat-timeline-refused-unvouched = { $tool } was refused: Ensemblr can't vouch for this tool.
chat-timeline-refused-afk = { $tool } was refused: AFK was on, so nothing could wait for you.
chat-timeline-refused-afk-history = { $tool } was refused: AFK was on, and this merges or rewrites history.
chat-timeline-refused-compute-queue = { $tool } was refused: heavy commands run through the Compute queue.
chat-timeline-refused-harness-launch = { $tool } was refused: agents start other agents as Ensemblr Sessions.
chat-timeline-refused-linked-directory = { $tool } was refused: linked directories are read only.
chat-timeline-refused-other-worktree = { $tool } was refused: a child worktree's agent writes only in its own worktree.
chat-timeline-refused-not-planning = { $tool } was refused: Plan Mode is off.
chat-timeline-refused-plan-enter = { $tool } was refused: only you turn Plan Mode on.
chat-timeline-refused-descendant = { $tool } was refused: only the main agent submits plans or asks you.
chat-timeline-refused-unreachable = { $tool } was refused: Ensemblr couldn't check it.
chat-timeline-refused-connector-off = { $tool } was refused: you turned its Connector off for this Session.
chat-timeline-refused-unanswered = { $tool } was refused: nobody answered in time.

# The rule that refused a tool, as the Details of its row name it.
chat-timeline-rule-read-only = Permission mode: Read only
chat-timeline-rule-plan-mode = Plan Mode was on for this Session
chat-timeline-rule-unvouched = Tool not vouched for by Ensemblr
chat-timeline-rule-afk = AFK was on for this Session
chat-timeline-rule-afk-history = AFK refuses merges and history rewrites
chat-timeline-rule-compute-queue = Heavy commands go through the Compute queue
chat-timeline-rule-harness-launch = Agents start other agents as Ensemblr Sessions
chat-timeline-rule-linked-directory = Linked directories are read only
chat-timeline-rule-other-worktree = A child worktree's agent writes only in its own worktree
chat-timeline-rule-not-planning = Plan Mode is off: plans can't be submitted
chat-timeline-rule-plan-enter = Only the user turns Plan Mode on
chat-timeline-rule-descendant = Only the main agent submits plans or asks the user
chat-timeline-rule-unreachable = The daemon couldn't check the call
chat-timeline-rule-connector-off = The tool's Connector is off for this Session
chat-timeline-rule-unanswered = The approval timed out
# The Details line naming that rule. $rule is one of the lines above.
chat-timeline-rule = Rule: { $rule }

# The empty tab's first line. $agent is the Harness.
chat-timeline-new-chat = New chat with { $agent }
# The approval card's title. $agent is the Harness, or "The agent". $tool is the tool.
chat-timeline-wants-to-use = { $agent } wants to use { $tool }
# Which of the waiting requests or Questions shows, such as "1 of 3"; keep it short.
chat-timeline-position = { $index } of { $of }
# The question card's title with one Question. $agent is the Harness, or "The agent".
chat-timeline-has-a-question = { $agent } has a question
# The note field's placeholder. $agent is the Harness.
chat-timeline-note-for = A note for { $agent }…
# The note field's placeholder when no Harness is known.
chat-timeline-note-for-agent = A note for the agent…
# A Question's step whose header is too long for a tab; keep it short. $number counts from 1.
chat-timeline-step-title = Question { $number }
# The review's progress when every question is answered.
chat-timeline-all-answered = All answered
# The review's progress, such as "2 of 3 answered".
chat-timeline-answered-count = { $answered } of { $of } answered
# The key hint under a Question: the keys that choose, such as "↑↓ 1-4". $max is the highest number key.
chat-timeline-choose-keys = ↑↓ 1-{ $max }
# The key hint under a Question that takes several options: what the keys do.
chat-timeline-choose-toggle = toggle
# The key hint under a Question that takes one option: what the keys do.
chat-timeline-choose-choose = choose

# A search call's target. $pattern is what it searched for, $path where.
chat-timeline-grep-in = { $pattern } in { $path }
# The last line of a long tool input cut short. $count is how many lines are left out.
chat-timeline-input-more-lines = { $count ->
    [one] … { $count } more line
   *[other] … { $count } more lines
}
# A call row's sentence when it failed without saying why. $verb is the call's verb, such as Read.
chat-timeline-verb-failed = { $verb } failed
# A background task row's tooltip. $id is the task's id.
chat-timeline-task-tip = Task { $id }
# Why a worktree merge was refused, as a clause inside the sentence about the merge.
chat-timeline-worktree-why-conflicts = it conflicts with the root
chat-timeline-worktree-why-child-dirty = it has uncommitted changes
chat-timeline-worktree-why-root-dirty = the root has uncommitted changes
chat-timeline-worktree-why-child-busy = a Session in it still works
chat-timeline-worktree-why-nothing-to-merge = there is nothing to merge
chat-timeline-worktree-why-git-too-old = this git is too old
chat-timeline-worktree-why-not-live = it is no longer live
chat-timeline-worktree-why-failed = it failed
# A Read call's line in the ledger. { $target } is the file and its lines, shown in the target's own style: a language that puts the file first or last writes the message that way.
chat-timeline-tool-read = Read { $target }
# A Write call's line. { $target } is the file written.
chat-timeline-tool-write = Write { $target }
# An Edit call's line. { $target } is the file edited.
chat-timeline-tool-edit = Edit { $target }
# An apply-patch call's line. { $target } is the first file the patch touches.
chat-timeline-tool-patch = Patch { $target }
# A shell call's line. { $target } is the command, shown as code.
chat-timeline-tool-bash = Bash { $target }
# A text search call's line. { $target } is the pattern, and where it looked when that is named.
chat-timeline-tool-grep = Grep { $target }
# A file-name search call's line. { $target } is the pattern.
chat-timeline-tool-glob = Glob { $target }
# A directory listing call's line. { $target } is the folder.
chat-timeline-tool-list = List { $target }
# A web fetch call's line. { $target } is the address.
chat-timeline-tool-fetch = Fetch { $target }
# A web search call's line. { $target } is the query.
chat-timeline-tool-search = Search { $target }
# A Subagent launch's line. { $target } is its short description.
chat-timeline-tool-subagent = Subagent { $target }
# The line of a task list update, which names no target.
chat-timeline-tool-tasks = Tasks

# A file's right click menu: a tool line's, or an opened picture's.
chat-timeline-open-in-tab = Open in Tab
chat-timeline-open-diff-in-tab = Open Diff in Tab
chat-timeline-open-in-image-viewer = Open in Image Viewer
chat-timeline-show-in-folder = Show in Folder
