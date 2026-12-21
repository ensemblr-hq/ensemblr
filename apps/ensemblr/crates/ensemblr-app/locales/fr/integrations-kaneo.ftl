# Same as English.
integrations-kaneo-name = Kaneo
# The connect row's name while no account is listed.
integrations-kaneo-not-connected = Aucun compte Kaneo n'est connecté
integrations-kaneo-description = Chaque compte accède à vos organisations Kaneo et projets Kaneo.
integrations-kaneo-connect = Connecter Kaneo
integrations-kaneo-connect-key = Connecter avec une clé API
integrations-kaneo-browser = Se connecter dans le navigateur
integrations-kaneo-address = Adresse Kaneo
integrations-kaneo-address-help = L’adresse où vous ouvrez Kaneo. HTTPS est requis sauf pour localhost et la boucle locale.
integrations-kaneo-api-address = Adresse API (facultative)
integrations-kaneo-key = Clé API
integrations-kaneo-key-help = Créez une clé dans Kaneo : Settings → Account → API Keys.
integrations-kaneo-key-required = Saisissez une clé API ou connectez-vous dans le navigateur.
integrations-kaneo-connected = Connecté
integrations-kaneo-reconnect = Reconnecter
integrations-kaneo-reconnect-required = Reconnexion requise
integrations-kaneo-unreachable = Inaccessible
integrations-kaneo-spec-refused = Spécification refusée
integrations-kaneo-disconnect = Déconnecter
# The question the disconnect dialog asks.
integrations-kaneo-disconnect-title = Déconnecter ce compte Kaneo ?
integrations-kaneo-disconnect-body = Son jeton et ses tickets en cache sont supprimés de cet ordinateur.
integrations-kaneo-address-invalid = Saisissez une adresse HTTPS valide ; HTTP uniquement en local.
integrations-kaneo-spec-notice = Il manque { $missing } à cette instance Kaneo. Pris en charge depuis { $floor }.
integrations-kaneo-unauthorized = Kaneo a refusé le secret. Reconnectez le compte.
integrations-kaneo-rate-limited = Kaneo limite les requêtes. Réessayez plus tard.
integrations-kaneo-sign-in-timed-out = La connexion à Kaneo a expiré. Réessayez.
integrations-kaneo-sign-in-denied = La connexion à Kaneo a été refusée. Réessayez.
integrations-kaneo-sign-in-canceled = La connexion à Kaneo a été annulée.
integrations-kaneo-ports-busy = Les ports de retour sont occupés. Fermez une autre connexion et réessayez.
integrations-kaneo-asset-host-refused = Kaneo a refusé l’adresse de la pièce jointe.
integrations-kaneo-narrowed = Certains comptes Kaneo sont inaccessibles. Les issues en cache sont affichées.
integrations-kaneo-close-out-skipped = Impossible de fermer l’issue Kaneo liée.
integrations-kaneo-project-key-ambiguous = Cette clé correspond à plusieurs projets Kaneo. Indiquez un identifiant de projet Kaneo.
integrations-kaneo-sync-paused = La synchronisation Kaneo est en pause à cause de la limite. Elle reprendra à la prochaine actualisation.
# Same as English.
integrations-kaneo-account-line = Connecté en tant que { $user } · { $state }{ $has-refusal ->
        [yes] { " " }· { $refusal }
       *[no] { "" }
    }{ $has-expiry ->
        [yes] { " " }· { $expiry }
       *[no] { "" }
    }
integrations-kaneo-expires = Expiration de la session : { $expiry }
integrations-kaneo-copy-note = Le secret Kaneo est copié une fois dans le stockage des secrets de l’environnement choisi.

# Same as English.
integrations-kaneo-account-name = { $name } · { $detail }
integrations-kaneo-account-name-both = { $name } · { $authority } · { $person }
# Same as English.
integrations-kaneo-copy-name = Kaneo: { $account }

integrations-kaneo-disconnect-body-fleet = Son jeton et ses tickets en cache sont supprimés de toutes les machines de votre flotte.
