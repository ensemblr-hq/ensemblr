## The keyring's, Machine Identities' and Secret rows' words.

# The Secrets pane's line while the computer that holds its Project isn't connected, so nothing it asks can be read or saved.
integrations-secrets-not-connected = L'ordinateur qui héberge ce projet n'est pas connecté : ses secrets ne peuvent être ni lus ni enregistrés.
# Why one Machine Identity's projects are missing from a merged picker. Case: auth-failed.
integrations-secrets-narrowed-auth-failed = Impossible de lister les projets Infisical de { $label } : ses identifiants client ont été refusés.
# Why one Machine Identity's projects are missing from a merged picker. Case: unreachable.
integrations-secrets-narrowed-unreachable = Impossible de lister les projets Infisical de { $label } : son instance est injoignable.
# Why one Machine Identity's projects are missing from a merged picker. Case: keyring-unavailable.
integrations-secrets-narrowed-keyring-unavailable = Impossible de lister les projets Infisical de { $label } : le trousseau n'a pas fourni son secret client.
# Why one Machine Identity's projects are missing from a merged picker. Case: secret-missing.
integrations-secrets-narrowed-secret-missing = Impossible de lister les projets Infisical de { $label } : son secret client est absent du trousseau.
# What `failure` says. Case: keyring-unavailable.
integrations-secrets-failure-keyring-unavailable = Aucun trousseau n'est disponible. Choisissez le stockage dans un fichier chiffré avant d'enregistrer un secret.
# What `failure` says. Case: infisical-insecure-url.
integrations-secrets-failure-infisical-insecure-url = Utilisez HTTPS pour Infisical, sauf pour une instance sur cet ordinateur.
# What `failure` says. Case: infisical-auth-failed.
integrations-secrets-failure-infisical-auth-failed = Infisical a refusé cet ID client et ce secret client.
# What `failure` says. Case: infisical-unreachable.
integrations-secrets-failure-infisical-unreachable = Infisical est injoignable.
# What `failure` says. Case: unknown-infisical-account.
integrations-secrets-failure-unknown-infisical-account = Cette identité machine n'est plus sur cet ordinateur.
# What `failure` says. Case: infisical-no-account.
integrations-secrets-failure-infisical-no-account = Aucune identité machine n'accède à l'instance Infisical liée.
# What `failure` says. Case: infisical-ambiguous-account.
integrations-secrets-failure-infisical-ambiguous-account = Choisissez l'identité machine qui doit résoudre ce lien vers les secrets.
# What `failure` says. Case: invalid-env-name.
integrations-secrets-failure-invalid-env-name = Utilisez un nom de variable d'environnement tel que API_KEY. Les noms commençant par ENSEMBLR_ sont réservés.
# What `notice` says. Case: infisical-fallback-used.
integrations-secrets-notice-infisical-fallback-used = Infisical n'a pas répondu : ce lancement a utilisé les dernières valeurs reçues.
# What `notice` says. Case: infisical-unavailable.
integrations-secrets-notice-infisical-unavailable = Infisical n'a pas répondu. Le processus a démarré sans ses variables.
# What `notice` says. Case: infisical-no-account-for-link.
integrations-secrets-notice-infisical-no-account-for-link = Ce lien vers les secrets n'a aucune identité machine correspondante sur cet ordinateur.
# What `notice` says. Case: weak-secret-store-in-use.
integrations-secrets-notice-weak-secret-store-in-use = Les secrets sont dans un fichier chiffré dont la clé est à côté. C'est moins sûr que le trousseau du système.
# A Secrets notice's fix, where a Workspace shows it.
integrations-secrets-open-secrets = Ouvrir les réglages des secrets
# The tooltip of a Workspace's Secrets notice's ×.
integrations-secrets-hide-notice = Masquer dans cet espace de travail jusqu'au redémarrage d'Ensemblr
# The Project's link that no Machine Identity here can read.
integrations-secrets-no-identity = Aucune identité machine de cet ordinateur ne peut lire ce lien : les lancements n'en reçoivent aucun secret.
# Keyring.
integrations-secrets-keyring = Stockage des secrets
# Keyring line.
integrations-secrets-keyring-line = Où cet ordinateur conserve les identifiants et les secrets.
# The same inside a Fleet: it stands above the three account lists.
integrations-secrets-keyring-line-fleet = Où cet ordinateur conserve les identifiants et les secrets. Les comptes Linear, Kaneo et Infisical sont partagés avec toutes les machines de votre flotte.
# The store's row in its card: where they are kept now.
integrations-secrets-stored-in = Stockés dans
# System keyring.
integrations-secrets-system-keyring = Trousseau du système
# Weak file.
integrations-secrets-weak-file = Fichier chiffré (moins sûr)
# Memory.
integrations-secrets-memory = Mémoire uniquement
# Unavailable.
integrations-secrets-unavailable = Indisponible
# Accept weak.
integrations-secrets-accept-weak = Utiliser un fichier chiffré
# Confirm weak.
integrations-secrets-confirm-weak = Utiliser un fichier chiffré
# Weak question.
integrations-secrets-weak-question = Conserver les secrets dans un fichier chiffré ?
# Weak warning.
integrations-secrets-weak-warning = Le fichier est chiffré, mais sa clé est stockée à côté. Quiconque peut lire les deux fichiers peut récupérer les secrets.
# Identities.
# Same as English.
integrations-secrets-identities = Infisical
# Identities line.
integrations-secrets-identities-line = Chaque identité ne peut lire que les projets Infisical auxquels elle a accès.
# Add identity.
integrations-secrets-add-identity = Ajouter une identité machine
# Recheck.
integrations-secrets-recheck = Vérifier à nouveau
# Remove.
integrations-secrets-remove = Retirer
# Remove line.
integrations-secrets-remove-line = Les projets liés par son intermédiaire ne reçoivent plus leurs secrets tant que vous ne la rajoutez pas.
# The question before removing a Machine Identity.
integrations-secrets-remove-question = Retirer { $label } ?
# Connected.
integrations-secrets-connected = Connectée
# Auth failed.
integrations-secrets-auth-failed = Identifiants client refusés
# Unreachable.
integrations-secrets-unreachable = Instance injoignable
# Keyring unavailable.
integrations-secrets-keyring-unavailable = Trousseau indisponible : son secret client n'a pas pu être lu
# Secret missing.
integrations-secrets-secret-missing = Secret client absent : ajoutez à nouveau l'identité machine
# Label.
integrations-secrets-label = Nom
# Site.
# Same as English.
integrations-secrets-site = Instance
# The hint under the instance field. $us and $eu are the two cloud addresses.
integrations-secrets-site-hint = États-Unis : { $us } · UE : { $eu }
# Client id.
integrations-secrets-client-id = ID client
# Client secret.
integrations-secrets-client-secret = Secret client
# The fields' placeholders: an example where a label would only repeat.
integrations-secrets-label-placeholder = Par exemple production
# Client id placeholder.
integrations-secrets-client-id-placeholder = Depuis l'authentification universelle de l'identité
# Add.
integrations-secrets-add = Ajouter
# Cancel.
integrations-secrets-cancel = Annuler
# Repo link.
integrations-secrets-repo-link = Lien vers les secrets
# Repo link line.
integrations-secrets-repo-link-line = Un lien désigne un projet, un environnement et un chemin Infisical. Les valeurs ne sont résolues qu'au démarrage d'un terminal ou d'un script.
# Secret rows.
integrations-secrets-secret-rows = Lignes de secret
# Secret rows line.
integrations-secrets-secret-rows-line = Les valeurs sont en écriture seule. Ensemblr affiche les noms et les champs de remplacement, jamais les valeurs stockées.
# Value.
integrations-secrets-value = Nouvelle valeur
# Delete.
integrations-secrets-delete = Supprimer
# Delete line.
integrations-secrets-delete-line = Sa valeur disparaît de cet ordinateur et ne peut pas être récupérée.
# The question before deleting a secret.
integrations-secrets-delete-question = Supprimer { $name } ?
# No link.
integrations-secrets-no-link = Aucun lien Infisical n'est défini pour ce dépôt.
# Loading.
integrations-secrets-loading = Lecture des secrets…
# App scope.
# Same as English.
integrations-secrets-app-scope = App
# Repository scope.
integrations-secrets-repository-scope = Dépôt
# Workspace scope.
integrations-secrets-workspace-scope = Espace de travail
# Link project.
integrations-secrets-link-project = Projet
# Link environment.
integrations-secrets-link-environment = Environnement
# Link path.
integrations-secrets-link-path = Chemin
integrations-secrets-link-path-line = / lit le dossier racine de l'environnement.
# Save link.
integrations-secrets-save-link = Enregistrer le lien
# Save detected line.
integrations-secrets-save-detected-line = Enregistrer écrit cette sélection dans .ensemblr/settings.toml.
# Detected.
integrations-secrets-detected = Détecté depuis .infisical.json
# Committed.
integrations-secrets-committed = Enregistré dans .ensemblr/settings.toml
# Dismiss.
integrations-secrets-dismiss = Ignorer
# Choose identity.
integrations-secrets-choose-identity = Choisir l'identité
# Workspace.
integrations-secrets-workspace = Écrire via l'espace de travail
# Site needs https.
integrations-secrets-site-needs-https = L'adresse commence par https://.
# Needs client id.
integrations-secrets-needs-client-id = Saisissez l'ID client de l'identité.
# Needs secret.
integrations-secrets-needs-secret = Saisissez le secret client de l'identité.
# More than one Machine Identity matches the instance.
integrations-secrets-ambiguous-identity = Plusieurs identités correspondent à cette instance.
# The heading over the names a Secret resolves to.
integrations-secrets-resolved-names = Noms résolus
# A stored Secret's line.
integrations-secrets-stored-here = Stocké sur cet ordinateur. La valeur reste masquée.
# Under the new Secret's name.
integrations-secrets-name-replaces = Un nom existant remplace sa valeur.
# Secrets with no Project chosen.
integrations-secrets-choose-project = Choisissez un projet pour modifier ses secrets.
# A link whose Machine Identity is gone.
integrations-secrets-unknown-identity = Identité inconnue
# What a computer-wide Secret reaches.
integrations-secrets-scope-everywhere = Tous les projets et espaces de travail de cet ordinateur.
# What a Project's Secret reaches.
integrations-secrets-scope-project = Tous les espaces de travail de ce projet.
# What a Workspace's Secret reaches.
integrations-secrets-scope-workspace = Uniquement l'espace de travail sélectionné.
# The empty list of machine identities.
integrations-secrets-no-identities = Aucune identité machine pour l'instant
# The add row's name once an identity is listed.
integrations-secrets-another-identity = Autre identité machine
# The add dialog's line: what a machine identity is for.
integrations-secrets-add-identity-line = Une identité machine permet à Ensemblr de lire les secrets de vos projets depuis Infisical sur cet ordinateur, au démarrage d'un terminal ou d'un script.
# Under the client secret field.
integrations-secrets-secret-once = Il est envoyé une seule fois et n'est plus jamais affiché.

integrations-secrets-remove-line-fleet = Elle est retirée de toutes les machines de votre flotte. Les projets liés par son intermédiaire ne reçoivent plus leurs secrets tant que vous ne l’ajoutez pas à nouveau.

integrations-secrets-delete-line-fleet = Sa valeur disparaît de toutes les machines de votre flotte et ne peut pas être récupérée.

integrations-secrets-stored-shared = Partagé avec votre flotte. La valeur reste masquée.

integrations-secrets-stored-only-here = Uniquement sur cette machine. La valeur reste masquée.

integrations-secrets-only-here = Uniquement sur cette machine

integrations-secrets-share-question = Partager { $name } avec votre flotte ?

integrations-secrets-share-line = Votre flotte a déjà une ligne de ce nom. Cette valeur la remplace sur toutes les machines.

integrations-secrets-share-ok = Partager
