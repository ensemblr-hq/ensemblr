## A Session's live status: the activity strip's trigger and popover, and the composer strip's refused model change.

# The activity strip's trigger while the Harness compacts; keep it short.
chat-status-compacting = Compactage…

# The status popover's title while the Harness retries. Also the trigger's text when no attempt is known.
chat-status-retrying-title = Nouvelle tentative
# The status popover's title while the Harness compacts.
chat-status-compacting-title = Compactage
# The status popover's title while the Harness is silent. Also the trigger's text.
chat-status-unresponsive-title = Ne répond pas

# A row label in the retry popover: when the next attempt happens.
chat-status-next-attempt = Prochaine tentative
# A row label in the retry popover: the last error.
chat-status-last-error = Dernière erreur
# A row label in the Not responding popover: how long the Harness has been silent.
chat-status-silent-for = Silencieux depuis

# The Stop button on the Not responding popover.
chat-status-stop = Arrêter
# The line under Stop. $agent is the Harness's name, or "The Harness" when unknown.
chat-status-stop-line = Met fin au tour uniquement. { $agent } continue de tourner.
# The Harness's name in a sentence when the Session's Harness isn't known.
chat-status-the-harness = Le harnais

# The composer strip's button after a refused model change.
chat-status-pick-another-model = Choisir un autre modèle
# The tooltip of that button.
chat-status-pick-another-model-tip = Ouvrir le sélecteur de modèle.

# A length of silence in the trigger. $count is whole minutes, at least 1.
# Same as English.
chat-status-minutes = { $count } min
# The trigger while the Harness retries, with the attempt and its limit.
chat-status-retrying-of = Tentative { $attempt } sur { $max }
# The trigger while the Harness retries, with the attempt only.
chat-status-retrying-attempt = Tentative { $attempt }
# The retry's countdown. $clock is m:ss.
chat-status-next-in = prochaine dans { $clock }
# The trigger's line: the status, a dot, then its detail. Keep it short.
# Same as English.
chat-status-with-tail = { $head } · { $tail }

# The trigger's tooltip while the Harness retries. $name is the Harness.
chat-status-tip-retrying = { $name } relance la requête de lui-même.
# The trigger's tooltip while the Harness compacts. $name is the Harness.
chat-status-tip-compacting = { $name } raccourcit son contexte pour continuer.
# The trigger's tooltip while the Harness is silent. $name is the Harness.
chat-status-tip-unresponsive = { $name } n'a rien dit depuis un moment. Redémarrez-le ou arrêtez le tour.

# The popover's text while the Harness retries. $name is the Harness.
chat-status-body-retrying = La requête a échoué et { $name } la relance de lui-même. Rien n'est perdu.
# The popover's text while the Harness compacts. $name is the Harness.
chat-status-body-compacting = { $name } résume la conversation pour que le tour puisse continuer.
# The popover's text while the Harness is silent. $name is the Harness.
chat-status-body-unresponsive = Aucun signe de { $name } depuis trois minutes alors qu'un tour est en cours. Il est peut-être bloqué. Ensemblr n'agira pas de lui-même.

# The Restart button when the Harness isn't known.
chat-status-restart = Redémarrer
# The Restart button. $name is the Harness.
chat-status-restart-named = Redémarrer { $name }
# The line under Restart: what it does.
chat-status-restart-line = Met fin à ce tour et laisse la session inactive jusqu'à votre prochain message.
