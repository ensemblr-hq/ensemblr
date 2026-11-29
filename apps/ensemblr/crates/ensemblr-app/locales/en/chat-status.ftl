## A Session's live status: the activity strip's trigger and popover, and the composer strip's refused model change.

# The activity strip's trigger while the Harness compacts; keep it short.
chat-status-compacting = Compacting…

# The status popover's title while the Harness retries. Also the trigger's text when no attempt is known.
chat-status-retrying-title = Retrying
# The status popover's title while the Harness compacts.
chat-status-compacting-title = Compacting
# The status popover's title while the Harness is silent. Also the trigger's text.
chat-status-unresponsive-title = Not responding

# A row label in the retry popover: when the next attempt happens.
chat-status-next-attempt = Next attempt
# A row label in the retry popover: the last error.
chat-status-last-error = Last error
# A row label in the Not responding popover: how long the Harness has been silent.
chat-status-silent-for = Silent for

# The Stop button on the Not responding popover.
chat-status-stop = Stop
# The line under Stop. $agent is the Harness's name, or "The Harness" when unknown.
chat-status-stop-line = Ends the turn only. { $agent } keeps running.
# The Harness's name in a sentence when the Session's Harness isn't known.
chat-status-the-harness = The Harness

# The composer strip's button after a refused model change.
chat-status-pick-another-model = Pick another model
# The tooltip of that button.
chat-status-pick-another-model-tip = Open the model picker.

# A length of silence in the trigger. $count is whole minutes, at least 1.
chat-status-minutes = { $count } min
# The trigger while the Harness retries, with the attempt and its limit.
chat-status-retrying-of = Retrying { $attempt } of { $max }
# The trigger while the Harness retries, with the attempt only.
chat-status-retrying-attempt = Retrying { $attempt }
# The retry's countdown. $clock is m:ss.
chat-status-next-in = next in { $clock }
# The trigger's line: the status, a dot, then its detail. Keep it short.
chat-status-with-tail = { $head } · { $tail }

# The trigger's tooltip while the Harness retries. $name is the Harness.
chat-status-tip-retrying = { $name } is trying the request again by itself.
# The trigger's tooltip while the Harness compacts. $name is the Harness.
chat-status-tip-compacting = { $name } is shortening its context to carry on.
# The trigger's tooltip while the Harness is silent. $name is the Harness.
chat-status-tip-unresponsive = { $name } has said nothing for a while. Restart it or stop the turn.

# The popover's text while the Harness retries. $name is the Harness.
chat-status-body-retrying = The request failed and { $name } is trying again by itself. Nothing is lost.
# The popover's text while the Harness compacts. $name is the Harness.
chat-status-body-compacting = { $name } is summarising the conversation so the turn can carry on.
# The popover's text while the Harness is silent. $name is the Harness.
chat-status-body-unresponsive = No word from { $name } for three minutes while a turn runs. It may be stuck. Ensemblr won't act by itself.

# The Restart button when the Harness isn't known.
chat-status-restart = Restart
# The Restart button. $name is the Harness.
chat-status-restart-named = Restart { $name }
# The line under Restart: what it does.
chat-status-restart-line = Ends this turn and leaves the Session idle until your next message.
