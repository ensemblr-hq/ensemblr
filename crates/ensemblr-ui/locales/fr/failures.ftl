## What both apps say when a turn or an agent failed (ADR 0211, 0327).

ui-failure-rate-limit = { $agent } a atteint la limite de débit de son offre.
ui-failure-billing = Le compte fournisseur de { $agent } ne peut pas payer ce tour.
ui-failure-refusal = Le modèle de { $agent } a refusé de répondre.
ui-failure-crash-status = { $agent } s'est arrêté : son processus s'est terminé avec le statut { $status }.
ui-failure-crash-killed = { $agent } s'est arrêté : son processus a été tué.
ui-failure-disconnected = { $agent } a perdu sa connexion au fournisseur.
ui-failure-not-signed-in = { $agent } n'est pas connecté, ou sa connexion a expiré.
ui-failure-other = { $agent } s'est arrêté sur une erreur.
ui-failure-account-blocked = { $agent } : le fournisseur a bloqué ce compte.
ui-failure-provider-unavailable = Le fournisseur de { $agent } est indisponible.
ui-failure-invalid-request = Le fournisseur de { $agent } a rejeté la requête.
ui-failure-model-unavailable = Le modèle de { $agent } n'est pas disponible pour ce compte.
ui-failure-context-full = La discussion ne tient plus dans la fenêtre de contexte de { $agent }.
ui-failure-limit-output = { $agent } a atteint la limite de sortie du modèle pour ce tour.
ui-failure-limit-turns = { $agent } a atteint sa limite de tours.
ui-failure-limit-spend = { $agent } a atteint sa limite de dépense pour ce tour.
ui-failure-limit-attempts = { $agent } a épuisé ses tentatives.
ui-failure-cancelled-harness = { $agent } a annulé le tour.
ui-failure-cancelled-hook = Un hook a arrêté { $agent }.

ui-failure-agent-next-sign-in = Connectez-vous, puis redemandez ce travail.
ui-failure-agent-next-pi = Lancez pi dans un terminal, saisissez /login, puis redemandez ce travail.
ui-failure-agent-next-plan = Vérifiez l'offre et la facturation, puis redemandez ce travail.
ui-failure-agent-next-wait = Patientez un instant, puis redemandez ce travail.
ui-failure-agent-next-model = Redemandez ce travail avec un autre modèle.
ui-failure-agent-next-again = Vous pouvez redemander ce travail.

ui-failure-sign-in = Se connecter
ui-failure-switch-model = Changer de modèle
ui-failure-open-status-page = Ouvrir la page d'état
ui-failure-open-diagnostics = Ouvrir les diagnostics

ui-failure-details = Détails
# Same as English.
ui-failure-http-status = HTTP { $status }
