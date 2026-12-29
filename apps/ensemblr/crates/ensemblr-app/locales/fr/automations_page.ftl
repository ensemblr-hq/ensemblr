automations-page-add = Ajouter
automations-page-add-pickup = Prise en charge de tickets…
automations-page-add-command = Commande planifiée…
automations-page-add-pickup-button = Ajouter une prise en charge
automations-page-add-command-button = Ajouter une commande planifiée
automations-page-add-own = Ou ajoutez les vôtres
automations-page-factory = Configurer la factory
automations-page-add-factory = Configurer la factory
automations-page-factory-button = Configurer
automations-page-factory-body = Les agents trient vos tickets et ouvrent une pull request pour chacun de ceux qui sont prêts. La configuration ouvre un chat dans un nouvel espace de travail avec le message déjà écrit : envoyez-le, fusionnez la branche, puis activez ici les prises en charge.
automations-page-creating = Création de l’espace de travail…
automations-page-runs-on = S’exécute sur
automations-page-use-default = Utiliser la machine par défaut ({ $machine })
automations-page-not-cloned-there = Pas cloné là-bas
automations-page-change-default = Changer la machine par défaut…
automations-page-line-follows = Utilise votre machine par défaut. Vous pouvez en choisir une autre pour ce dépôt seulement.
automations-page-line-own = Choisie pour ce dépôt seulement. Votre machine par défaut est { $machine }.
automations-page-line-own-alone = Choisie pour ce dépôt seulement.
automations-page-line-no-remote = Sans dépôt git distant, ce dépôt utilise toujours la machine par défaut.
automations-page-line-no-remote-elsewhere = Sans dépôt git distant, ce dépôt utilise toujours la machine par défaut. { $machine } ne l’a pas, donc rien ne s’exécute.
automations-page-line-same-issues = { $first } et { $second } prennent les mêmes tickets, mais { $second } s’exécute sur { $machine }. Rien de nouveau ne démarre tant que les deux ne sont pas sur la même machine.
automations-page-line-stopping-shared = { $count ->
        [one] Démarre sur { $to } dès que { $from } aura terminé son travail sur des tickets que ce dépôt partage.
       *[other] Démarre sur { $to } dès que { $from } auront terminé leur travail sur des tickets que ce dépôt partage.
    }
automations-page-line-no-fleet = S’exécute sur cette machine.
automations-page-line-outside = { $machine } n’est pas dans votre flotte. Elle exécute ce que vous activez ici, quel que soit votre choix pour les autres.
automations-page-line-none = Aucune machine choisie, donc rien ne s’exécute.

# Under Runs on: the Machine the user chose for this repository alone was removed from the Fleet.
automations-page-line-removed = La machine choisie pour ce dépôt a quitté votre flotte. Choisissez-en une autre.
automations-page-line-unreachable = { $machine } est injoignable. Des automatisations s’y exécutent peut-être encore.
automations-page-line-outdated = { $machine } a besoin d’une mise à jour d’Ensemblr pour l’exécuter.
automations-page-line-stopping = { $count ->
        [one] Démarre sur { $to } quand { $from } aura fini son travail ici.
       *[other] Démarre sur { $to } quand { $from } auront fini leur travail ici.
    }
automations-page-line-asking = { $machine } interroge d’abord la flotte, puis démarre.
automations-page-line-not-cloned = Ce dépôt n’est pas sur { $machine }. Créez-y un espace de travail pour le cloner.
automations-page-new-workspace = Nouvel espace de travail
automations-page-issues-from = Tickets de
automations-page-edit-in-issues = Modifier dans Tickets
# Same as English.
automations-page-source = { $names } · { $tracker }
automations-page-pickups = Prises en charge de tickets
automations-page-commands = Commandes planifiées
automations-page-marked = Tickets marqués { $marker }
automations-page-not-merged = Non fusionnée. Committez et fusionnez { $workspace }, puis activez-la.
automations-page-open = Ouvrir { $workspace }
automations-page-off = Désactivée. Activez-la pour l’exécuter.
automations-page-off-no-machine = Désactivée. Choisissez d’abord une machine.
automations-page-off-connecting = Désactivée. Connexion à { $machine }.
automations-page-off-unreachable = Désactivée.
automations-page-off-outdated = Désactivée. { $machine } a besoin d’une mise à jour.
automations-page-off-not-cloned = Désactivée. Ce dépôt n’est pas sur { $machine }.
automations-page-command-changed = La commande a changé. Vérifiez-la, puis activez l’automatisation.
automations-page-prompt-changed = Le statut ou le prompt a changé. Vérifiez, puis activez l’automatisation.
automations-page-links-changed = Les liens de tickets ont changé. Vérifiez-les ci-dessus, puis activez l’automatisation.
automations-page-repository-changed = Le dépôt a changé. Vérifiez, puis activez l’automatisation.
automations-page-no-machine = Aucune machine choisie.
automations-page-connecting = Connexion à { $machine }.
automations-page-unreachable = { $machine } est injoignable.
automations-page-outdated = { $machine } a besoin d’une mise à jour.
automations-page-waiting = En attente de l’arrêt de { $machines }.
automations-page-held = En attente : voir « S’exécute sur ».
automations-page-not-cloned = Ce dépôt n’est pas sur { $machine }.
automations-page-signed-out = { $machine } n’est pas connectée à { $tracker }.
automations-page-signed-out-command = { $machine } n’est pas connectée à { $tracker }. Exécutez ceci sur { $machine } :
automations-page-connect = Connecter { $tracker }
automations-page-cli-missing = { $cli } n’est pas installé sur { $machine }.
automations-page-install-cli = Installer { $cli }
automations-page-no-source = Aucun ticket à prendre : rien n’est lié.
automations-page-link-issues = Lier des tickets
automations-page-unknown-marker = Aucun statut ni étiquette ne s’appelle { $marker }.
automations-page-failed = Échec il y a { $ago }.
automations-page-failed-exit = Échec il y a { $ago } : code { $code }.
automations-page-failed-reason = Échec il y a { $ago } : { $reason }
automations-page-running = En cours depuis { $span }.
automations-page-started = Il y a { $ago } : { $count ->
    [one] { $count } démarré
   *[other] { $count } démarrés
}
automations-page-none-ready = Il y a { $ago } : aucun ticket prêt
automations-page-checked = Il y a { $ago } : vérification pour archivage
automations-page-next = Prochaine dans { $span }
automations-page-edit = Modifier…
automations-page-show-run = Voir l’exécution
automations-page-runs = Exécutions…
automations-page-took = Durée : { $span }
automations-page-remove-body = Cette action la retire du settings.toml de { $workspace }. Elle s’exécute jusqu’à la fusion de cette branche.
automations-page-remove-body-new = Cette action la retire du settings.toml dans un nouvel espace de travail. Elle s’exécute jusqu’à la fusion de cette branche.
automations-page-form-command-title = Ajouter une commande planifiée
automations-page-form-command = Commande
automations-page-form-timeout = S’arrête après
automations-page-form-save-in = Enregistrer dans
automations-page-form-new-workspace = Nouvel espace de travail
automations-page-form-next = Ensuite : committez et fusionnez cette branche, puis activez-la ici.
automations-page-form-next-in = Ensuite : committez et fusionnez { $workspace }, puis activez-la ici.
automations-page-form-again = Ensuite : committez et fusionnez cette branche, puis réactivez-la ici. Elle reste désactivée d’ici là.
automations-page-form-again-in = Ensuite : committez et fusionnez { $workspace }, puis réactivez-la ici. Elle reste désactivée d’ici là.
automations-page-problem-command = Saisissez une commande.
automations-page-problem-timeout = Saisissez un entier suivi de s, m ou h, par exemple 1h.
automations-page-busy = Un espace de travail de ce dépôt est en cours de création. Réessayez dans un instant.
# In Edit, when the merged block changed under the dialog.
automations-page-form-base-changed = { $name } a changé sur la branche de base après l’ouverture de cette fenêtre. Rien n’a été enregistré. Enregistrez de nouveau pour remplacer ce changement par votre version.
# In Edit, when the Workspace saved in holds neither the merged block nor the one shown.
automations-page-form-other-block = { $workspace } contient une autre version de { $name }. Rien n’a été enregistré. Enregistrez plutôt dans Nouvel espace de travail.
# After Remove or Keep, when its Workspace went meanwhile.
automations-page-target-gone = { $workspace } a été archivé ou supprimé ; rien n’a été modifié.
automations-page-at-once = Tickets à la fois
automations-page-at-once-line = Nombre de tickets d’un dépôt traités par une machine.
automations-page-repositories = Dépôts
automations-page-cant-run = Exécution impossible. { $cause }
automations-page-failing = En échec
automations-page-at-work = { $count } en cours
automations-page-turned-off = Désactivées
automations-page-idle = Inactives
automations-page-missing = Impossible de joindre { $machines }. Les dépôts présents uniquement là-bas sont absents.
automations-page-none = Aucun dépôt n’a encore d’automatisations.
automations-page-none-hint = Ajoutez-en une dans la page Automatisations d’un dépôt.
automations-page-runs-title = Exécutions de { $name }
automations-page-runs-reading = Lecture des exécutions…
automations-page-runs-kept = Les 50 dernières exécutions sont conservées.
automations-page-runs-log = Voir le journal
automations-page-today = Aujourd’hui
automations-page-yesterday = Hier
automations-page-runs-span = De { $from } à { $to }
automations-page-runs-empty =
    { $count ->
        [one] { $count } exécution, aucun ticket n’était prêt
       *[other] { $count } exécutions, aucun ticket n’était prêt
    }
automations-page-runs-started = Démarrés : { $count }
automations-page-runs-left-out = { $count ->
        [one] { $count } ticket ignoré
       *[other] { $count } tickets ignorés
    }
automations-page-runs-ended = { $outcome } : { $reason }
automations-page-source-file = { $names } · { $tracker } · depuis `settings.toml`
automations-page-source-own = { $names } · { $tracker } · votre propre liste
automations-page-stopped = Arrêtée : voir « S’exécute sur ».
automations-page-cant-run-see = Exécution impossible : ouvrez-le pour savoir pourquoi
automations-page-signed-out-skipped = { $machine } n’est pas connectée à { $tracker }, ses tickets sont donc ignorés.
automations-page-signed-out-skipped-command = { $machine } n’est pas connectée à { $tracker }, ses tickets sont donc ignorés. Exécutez ceci sur { $machine } :
automations-page-cli-missing-skipped = { $cli } n’est pas installé sur { $machine }, les tickets { $tracker } sont donc ignorés.
automations-page-repositories-line = Ouvrez-en un pour changer où s’exécutent ses automatisations.
automations-page-open-automations-of = Ouvrir les automatisations de { $repository }
automations-page-show-all = Tout afficher
automations-page-show-less = Afficher moins
automations-page-started-of = Il y a { $ago } : { $started ->
    [one] { $started } démarré
   *[other] { $started } démarrés
} sur { $count }
automations-page-runs-started-of = Démarrés : { $started } sur { $count }
automations-page-shares-issues = Mêmes tickets que { $repository }, qui s’exécute sur { $machine }.
automations-page-form-issues-from = Tickets de { $sources }
automations-page-form-no-source = Aucun ticket n’est encore lié.
