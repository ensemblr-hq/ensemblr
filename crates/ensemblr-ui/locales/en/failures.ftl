## What both apps say when a turn or an agent failed (ADR 0211, 0328).

# A failed turn's or agent's sentence; each names the agent, such as Claude Code. Case: a rate limit.
ui-failure-rate-limit = { $agent } hit its plan's rate limit.
# The provider account is out of money.
ui-failure-billing = { $agent }'s provider account can't pay for this turn.
# The model refused.
ui-failure-refusal = { $agent }'s model declined to answer.
# The process exited. $status is its exit status.
ui-failure-crash-status = { $agent } stopped: its process exited with status { $status }.
# The process was killed.
ui-failure-crash-killed = { $agent } stopped: its process was killed.
# The connection to the provider broke.
ui-failure-disconnected = { $agent } lost its connection to the provider.
# Nobody is signed in, or the sign-in ran out; most agents don't say which.
ui-failure-not-signed-in = { $agent } isn't signed in, or its sign-in has expired.
# Anything else. Details has what the agent said.
ui-failure-other = { $agent } stopped with an error.
# The provider blocked the account.
ui-failure-account-blocked = { $agent }'s provider blocked this account.
# The provider is down or overloaded.
ui-failure-provider-unavailable = { $agent }'s provider is unavailable.
# The provider rejected the request.
ui-failure-invalid-request = { $agent }'s provider rejected the request.
# The account may not use the model.
ui-failure-model-unavailable = { $agent }'s model isn't available to this account.
# The conversation is too long.
ui-failure-context-full = The conversation no longer fits { $agent }'s context window.
# The model's limit on output.
ui-failure-limit-output = { $agent } hit the model's limit on output for this turn.
# A limit on turns.
ui-failure-limit-turns = { $agent } hit its limit on turns.
# A limit on spending.
ui-failure-limit-spend = { $agent } hit its spend limit for this turn.
# It ran out of attempts.
ui-failure-limit-attempts = { $agent } ran out of attempts.
# The agent cancelled the turn.
ui-failure-cancelled-harness = { $agent } cancelled the turn.
# A hook stopped it.
ui-failure-cancelled-hook = A hook stopped { $agent }.

# Under an agent's failure: what to do next. "This work" is what the agent was asked to do. Case: signing in helps.
ui-failure-agent-next-sign-in = Sign in, then ask for this work again.
# Case: Pi, which is signed in from its own program. Keep pi and /login as they are.
ui-failure-agent-next-pi = Run pi in a terminal and type /login, then ask for this work again.
# Case: a rate limit or billing.
ui-failure-agent-next-plan = Check the plan and billing, then ask for this work again.
# Case: the provider is down.
ui-failure-agent-next-wait = Wait a moment, then ask for this work again.
# Case: the model isn't available.
ui-failure-agent-next-model = Ask for this work again on another model.
# Any other case.
ui-failure-agent-next-again = You can ask for this work again.

# The buttons under a failure; keep them short. Starts the sign-in.
ui-failure-sign-in = Sign in
# Opens the model picker.
ui-failure-switch-model = Switch model
# Opens the provider's status page.
ui-failure-open-status-page = Open status page
# Opens Settings, Diagnostics.
ui-failure-open-diagnostics = Open diagnostics

# The disclosure under a failure, closed at first: the agent's own words.
ui-failure-details = Details
# A line under those words.
ui-failure-http-status = HTTP { $status }
