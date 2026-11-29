## A Session's live status: the activity strip's trigger and popover, and the composer strip's refused model change.

# The activity strip's trigger while the Harness compacts; keep it short.
chat-status-compacting = Verdichtet…

# The status popover's title while the Harness retries. Also the trigger's text when no attempt is known.
chat-status-retrying-title = Neuer Versuch
# The status popover's title while the Harness compacts.
chat-status-compacting-title = Verdichtet
# The status popover's title while the Harness is silent. Also the trigger's text.
chat-status-unresponsive-title = Reagiert nicht

# A row label in the retry popover: when the next attempt happens.
chat-status-next-attempt = Nächster Versuch
# A row label in the retry popover: the last error.
chat-status-last-error = Letzter Fehler
# A row label in the Not responding popover: how long the Harness has been silent.
chat-status-silent-for = Stumm seit

# The Stop button on the Not responding popover.
chat-status-stop = Stopp
# The line under Stop. $agent is the Harness's name, or "The Harness" when unknown.
chat-status-stop-line = Beendet nur den Turn. { $agent } läuft weiter.
# The Harness's name in a sentence when the Session's Harness isn't known.
chat-status-the-harness = Der Harness

# The composer strip's button after a refused model change.
chat-status-pick-another-model = Anderes Modell wählen
# The tooltip of that button.
chat-status-pick-another-model-tip = Modellauswahl öffnen.

# A length of silence in the trigger. $count is whole minutes, at least 1.
chat-status-minutes = { $count } Min.
# The trigger while the Harness retries, with the attempt and its limit.
chat-status-retrying-of = Versuch { $attempt } von { $max }
# The trigger while the Harness retries, with the attempt only.
chat-status-retrying-attempt = Versuch { $attempt }
# The retry's countdown. $clock is m:ss.
chat-status-next-in = nächster in { $clock }
# The trigger's line: the status, a dot, then its detail. Keep it short.
chat-status-with-tail = { $head } · { $tail }

# The trigger's tooltip while the Harness retries. $name is the Harness.
chat-status-tip-retrying = { $name } wiederholt die Anfrage selbstständig.
# The trigger's tooltip while the Harness compacts. $name is the Harness.
chat-status-tip-compacting = { $name } kürzt seinen Kontext, um weiterzumachen.
# The trigger's tooltip while the Harness is silent. $name is the Harness.
chat-status-tip-unresponsive = Seit einiger Zeit keine Antwort von { $name }. Starten Sie den Agenten neu oder stoppen Sie den Turn.

# The popover's text while the Harness retries. $name is the Harness.
chat-status-body-retrying = Die Anfrage ist fehlgeschlagen und { $name } versucht es selbstständig erneut. Nichts geht verloren.
# The popover's text while the Harness compacts. $name is the Harness.
chat-status-body-compacting = { $name } fasst die Unterhaltung zusammen, damit der Turn weiterlaufen kann.
# The popover's text while the Harness is silent. $name is the Harness.
chat-status-body-unresponsive = Seit drei Minuten kein Lebenszeichen von { $name }, obwohl ein Turn läuft. Es hängt womöglich. Ensemblr greift nicht von selbst ein.

# The Restart button when the Harness isn't known.
chat-status-restart = Neu starten
# The Restart button. $name is the Harness.
chat-status-restart-named = { $name } neu starten
# The line under Restart: what it does.
chat-status-restart-line = Beendet diesen Turn und lässt die Sitzung bis zu Ihrer nächsten Nachricht ruhen.
