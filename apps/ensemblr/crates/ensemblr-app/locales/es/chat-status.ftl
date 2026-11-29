## A Session's live status: the activity strip's trigger and popover, and the composer strip's refused model change.

# The activity strip's trigger while the Harness compacts; keep it short.
chat-status-compacting = Compactando…

# The status popover's title while the Harness retries. Also the trigger's text when no attempt is known.
chat-status-retrying-title = Reintentando
# The status popover's title while the Harness compacts.
chat-status-compacting-title = Compactando
# The status popover's title while the Harness is silent. Also the trigger's text.
chat-status-unresponsive-title = Sin respuesta

# A row label in the retry popover: when the next attempt happens.
chat-status-next-attempt = Próximo intento
# A row label in the retry popover: the last error.
chat-status-last-error = Último error
# A row label in the Not responding popover: how long the Harness has been silent.
chat-status-silent-for = Sin respuesta desde hace

# The Stop button on the Not responding popover.
chat-status-stop = Detener
# The line under Stop. $agent is the Harness's name, or "The Harness" when unknown.
chat-status-stop-line = Solo termina el turno. { $agent } sigue en ejecución.
# The Harness's name in a sentence when the Session's Harness isn't known.
chat-status-the-harness = El ejecutor

# The composer strip's button after a refused model change.
chat-status-pick-another-model = Elegir otro modelo
# The tooltip of that button.
chat-status-pick-another-model-tip = Abrir el selector de modelos.

# A length of silence in the trigger. $count is whole minutes, at least 1.
# Same as English.
chat-status-minutes = { $count } min
# The trigger while the Harness retries, with the attempt and its limit.
chat-status-retrying-of = Reintento { $attempt } de { $max }
# The trigger while the Harness retries, with the attempt only.
chat-status-retrying-attempt = Reintento { $attempt }
# The retry's countdown. $clock is m:ss.
chat-status-next-in = siguiente en { $clock }
# The trigger's line: the status, a dot, then its detail. Keep it short.
# Same as English.
chat-status-with-tail = { $head } · { $tail }

# The trigger's tooltip while the Harness retries. $name is the Harness.
chat-status-tip-retrying = { $name } está reenviando la solicitud por su cuenta.
# The trigger's tooltip while the Harness compacts. $name is the Harness.
chat-status-tip-compacting = { $name } está reduciendo el contexto para continuar.
# The trigger's tooltip while the Harness is silent. $name is the Harness.
chat-status-tip-unresponsive = { $name } lleva un tiempo sin responder. Reinícialo o detén el turno.

# The popover's text while the Harness retries. $name is the Harness.
chat-status-body-retrying = La solicitud falló y { $name } está reintentando por su cuenta. No se pierde nada.
# The popover's text while the Harness compacts. $name is the Harness.
chat-status-body-compacting = { $name } está resumiendo la conversación para continuar el turno.
# The popover's text while the Harness is silent. $name is the Harness.
chat-status-body-unresponsive = { $name } lleva tres minutos sin responder durante el turno. Puede que se haya bloqueado. Ensemblr esperará tu decisión.

# The Restart button when the Harness isn't known.
chat-status-restart = Reiniciar
# The Restart button. $name is the Harness.
chat-status-restart-named = Reiniciar { $name }
# The line under Restart: what it does.
chat-status-restart-line = Termina este turno y deja la sesión en espera hasta tu próximo mensaje.
