## A Session's live status: the activity strip's trigger and popover, and the composer strip's refused model change.

# The activity strip's trigger while the Harness compacts; keep it short.
chat-status-compacting = Compattazione…

# The status popover's title while the Harness retries. Also the trigger's text when no attempt is known.
chat-status-retrying-title = Nuovo tentativo
# The status popover's title while the Harness compacts.
chat-status-compacting-title = Compattazione
# The status popover's title while the Harness is silent. Also the trigger's text.
chat-status-unresponsive-title = Non risponde

# A row label in the retry popover: when the next attempt happens.
chat-status-next-attempt = Prossimo tentativo
# A row label in the retry popover: the last error.
chat-status-last-error = Ultimo errore
# A row label in the Not responding popover: how long the Harness has been silent.
chat-status-silent-for = Nessuna risposta da

# The Stop button on the Not responding popover.
chat-status-stop = Ferma
# The line under Stop. $agent is the Harness's name, or "The Harness" when unknown.
chat-status-stop-line = Termina solo il turno. { $agent } resta in esecuzione.
# The Harness's name in a sentence when the Session's Harness isn't known.
chat-status-the-harness = L’harness

# The composer strip's button after a refused model change.
chat-status-pick-another-model = Scegli un altro modello
# The tooltip of that button.
chat-status-pick-another-model-tip = Apri il selettore di modelli.

# A length of silence in the trigger. $count is whole minutes, at least 1.
# Same as English.
chat-status-minutes = { $count } min
# The trigger while the Harness retries, with the attempt and its limit.
chat-status-retrying-of = Tentativo { $attempt } di { $max }
# The trigger while the Harness retries, with the attempt only.
chat-status-retrying-attempt = Tentativo { $attempt }
# The retry's countdown. $clock is m:ss.
chat-status-next-in = prossimo tra { $clock }
# The trigger's line: the status, a dot, then its detail. Keep it short.
# Same as English.
chat-status-with-tail = { $head } · { $tail }

# The trigger's tooltip while the Harness retries. $name is the Harness.
chat-status-tip-retrying = { $name } sta riprovando la richiesta in autonomia.
# The trigger's tooltip while the Harness compacts. $name is the Harness.
chat-status-tip-compacting = { $name } sta riducendo il contesto per continuare.
# The trigger's tooltip while the Harness is silent. $name is the Harness.
chat-status-tip-unresponsive = { $name } tace da un po’. Riavvialo o ferma il turno.

# The popover's text while the Harness retries. $name is the Harness.
chat-status-body-retrying = La richiesta non è riuscita. { $name } riprova in autonomia. Nessun dato è andato perso.
# The popover's text while the Harness compacts. $name is the Harness.
chat-status-body-compacting = { $name } sta riassumendo la conversazione per proseguire il turno.
# The popover's text while the Harness is silent. $name is the Harness.
chat-status-body-unresponsive = { $name } tace da tre minuti durante il turno e potrebbe essersi bloccato. Ensemblr attende il tuo intervento.

# The Restart button when the Harness isn't known.
chat-status-restart = Riavvia
# The Restart button. $name is the Harness.
chat-status-restart-named = Riavvia { $name }
# The line under Restart: what it does.
chat-status-restart-line = Termina questo turno e lascia inattiva la sessione fino al tuo prossimo messaggio.
