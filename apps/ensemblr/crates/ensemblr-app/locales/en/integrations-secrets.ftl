## The keyring's, Machine Identities' and Secret rows' words.

# The Secrets pane's line while the computer that holds its Project isn't connected, so nothing it asks can be read or saved.
integrations-secrets-not-connected = The computer that holds this Project isn't connected, so its secrets can't be read or saved.
# Why one Machine Identity's projects are missing from a merged picker. Case: auth-failed.
integrations-secrets-narrowed-auth-failed = Couldn't list Infisical projects for { $label }: its client credentials were refused.
# Why one Machine Identity's projects are missing from a merged picker. Case: unreachable.
integrations-secrets-narrowed-unreachable = Couldn't list Infisical projects for { $label }: its instance could not be reached.
# Why one Machine Identity's projects are missing from a merged picker. Case: keyring-unavailable.
integrations-secrets-narrowed-keyring-unavailable = Couldn't list Infisical projects for { $label }: the keyring could not give its client secret.
# Why one Machine Identity's projects are missing from a merged picker. Case: secret-missing.
integrations-secrets-narrowed-secret-missing = Couldn't list Infisical projects for { $label }: its client secret is missing from the keyring.
# What `failure` says. Case: keyring-unavailable.
integrations-secrets-failure-keyring-unavailable = No keyring is available. Choose the encrypted file store before saving a secret.
# What `failure` says. Case: infisical-insecure-url.
integrations-secrets-failure-infisical-insecure-url = Use HTTPS for Infisical, except for an instance on this computer.
# What `failure` says. Case: infisical-auth-failed.
integrations-secrets-failure-infisical-auth-failed = Infisical refused that client ID and client secret.
# What `failure` says. Case: infisical-unreachable.
integrations-secrets-failure-infisical-unreachable = Infisical could not be reached.
# What `failure` says. Case: unknown-infisical-account.
integrations-secrets-failure-unknown-infisical-account = That Machine Identity is no longer on this computer.
# What `failure` says. Case: infisical-no-account.
integrations-secrets-failure-infisical-no-account = No Machine Identity reaches the linked Infisical instance.
# What `failure` says. Case: infisical-ambiguous-account.
integrations-secrets-failure-infisical-ambiguous-account = Choose which Machine Identity should resolve this Secrets link.
# What `failure` says. Case: invalid-env-name.
integrations-secrets-failure-invalid-env-name = Use an environment variable name such as API_KEY. ENSEMBLR_ names are reserved.
# What `notice` says. Case: infisical-fallback-used.
integrations-secrets-notice-infisical-fallback-used = Infisical did not answer, so this launch used the last values it returned.
# What `notice` says. Case: infisical-unavailable.
integrations-secrets-notice-infisical-unavailable = Infisical did not answer. The process started without its variables.
# What `notice` says. Case: infisical-no-account-for-link.
integrations-secrets-notice-infisical-no-account-for-link = This Secrets link has no matching Machine Identity on this computer.
# What `notice` says. Case: weak-secret-store-in-use.
integrations-secrets-notice-weak-secret-store-in-use = Secrets are in an encrypted file whose key is beside it. This is weaker than the system keyring.
# A Secrets notice's fix, where a Workspace shows it.
integrations-secrets-open-secrets = Open Secrets settings
# The tooltip of a Workspace's Secrets notice's ×.
integrations-secrets-hide-notice = Hide in this Workspace until Ensemblr restarts
# The Project's link that no Machine Identity here can read.
integrations-secrets-no-identity = No Machine Identity on this computer can read this link, so launches get none of its secrets.
# Keyring.
integrations-secrets-keyring = Secret storage
# Keyring line.
integrations-secrets-keyring-line = Where this computer keeps credentials and Secret rows.
# The same inside a Fleet: it stands above the three account lists.
integrations-secrets-keyring-line-fleet = Where this computer keeps credentials and Secret rows. Linear, Kaneo and Infisical accounts are shared with every Machine in your Fleet.
# The store's row in its card: where they are kept now.
integrations-secrets-stored-in = Stored in
# System keyring.
integrations-secrets-system-keyring = System keyring
# Weak file.
integrations-secrets-weak-file = Encrypted file (weaker)
# Memory.
integrations-secrets-memory = Memory only
# Unavailable.
integrations-secrets-unavailable = Unavailable
# Accept weak.
integrations-secrets-accept-weak = Use encrypted file
# Confirm weak.
integrations-secrets-confirm-weak = Use encrypted file
# Weak question.
integrations-secrets-weak-question = Keep secrets in an encrypted file?
# Weak warning.
integrations-secrets-weak-warning = The file is encrypted, but its key is stored beside it. Anyone who can read both files can recover the secrets.
# Identities.
integrations-secrets-identities = Infisical
# Identities line.
integrations-secrets-identities-line = Each identity can read only the Infisical projects it was granted.
# Add identity.
integrations-secrets-add-identity = Add machine identity
# Recheck.
integrations-secrets-recheck = Check again
# Remove.
integrations-secrets-remove = Remove
# Remove line.
integrations-secrets-remove-line = Projects linked through it stop getting their secrets until you add it again.
# The question before removing a Machine Identity.
integrations-secrets-remove-question = Remove { $label }?
# Connected.
integrations-secrets-connected = Connected
# Auth failed.
integrations-secrets-auth-failed = Client credentials refused
# Unreachable.
integrations-secrets-unreachable = Instance unreachable
# Keyring unavailable.
integrations-secrets-keyring-unavailable = Keyring unavailable, so its client secret couldn't be read
# Secret missing.
integrations-secrets-secret-missing = Client secret missing: add the Machine Identity again
# Label.
integrations-secrets-label = Name
# Site.
integrations-secrets-site = Instance
# The hint under the instance field. $us and $eu are the two cloud addresses.
integrations-secrets-site-hint = US: { $us } · EU: { $eu }
# Client id.
integrations-secrets-client-id = Client ID
# Client secret.
integrations-secrets-client-secret = Client secret
# The fields' placeholders: an example where a label would only repeat.
integrations-secrets-label-placeholder = Such as production
# Client id placeholder.
integrations-secrets-client-id-placeholder = From the identity's Universal Auth
# Add.
integrations-secrets-add = Add
# Cancel.
integrations-secrets-cancel = Cancel
# Repo link.
integrations-secrets-repo-link = Secrets link
# Repo link line.
integrations-secrets-repo-link-line = A link names an Infisical project, environment and path. Values are resolved only when a terminal or script starts.
# Secret rows.
integrations-secrets-secret-rows = Secret rows
# Secret rows line.
integrations-secrets-secret-rows-line = Values are write-only. Ensemblr shows names and replacement fields, never stored values.
# Value.
integrations-secrets-value = New value
# Delete.
integrations-secrets-delete = Delete
# Delete line.
integrations-secrets-delete-line = Its value goes from this computer and can't be brought back.
# The question before deleting a secret.
integrations-secrets-delete-question = Delete { $name }?
# No link.
integrations-secrets-no-link = No Infisical link is set for this repository.
# Loading.
integrations-secrets-loading = Reading secrets…
# App scope.
integrations-secrets-app-scope = App
# Repository scope.
integrations-secrets-repository-scope = Repository
# Workspace scope.
integrations-secrets-workspace-scope = Workspace
# Link project.
integrations-secrets-link-project = Project
# Link environment.
integrations-secrets-link-environment = Environment
# Link path.
integrations-secrets-link-path = Path
# Under the link's Path field: what a bare slash means.
integrations-secrets-link-path-line = / reads the environment's root folder.
# Save link.
integrations-secrets-save-link = Save link
# Save detected line.
integrations-secrets-save-detected-line = Save writes this selection to .ensemblr/settings.toml.
# Detected.
integrations-secrets-detected = Detected from .infisical.json
# Committed.
integrations-secrets-committed = Saved in .ensemblr/settings.toml
# Dismiss.
integrations-secrets-dismiss = Dismiss
# Choose identity.
integrations-secrets-choose-identity = Choose identity
# Workspace.
integrations-secrets-workspace = Write through Workspace
# Site needs https.
integrations-secrets-site-needs-https = The address starts with https://.
# Needs client id.
integrations-secrets-needs-client-id = Enter the identity's client ID.
# Needs secret.
integrations-secrets-needs-secret = Enter the identity's client secret.
# More than one Machine Identity matches the instance.
integrations-secrets-ambiguous-identity = More than one identity matches this instance.
# The heading over the names a Secret resolves to.
integrations-secrets-resolved-names = Resolved names
# A stored Secret's line.
integrations-secrets-stored-here = Stored on this computer. The value stays hidden.
# Under the new Secret's name.
integrations-secrets-name-replaces = Using an existing name replaces its value.
# Secrets with no Project chosen.
integrations-secrets-choose-project = Choose a Project to edit its secrets.
# A link whose Machine Identity is gone.
integrations-secrets-unknown-identity = Unknown identity
# What a computer-wide Secret reaches.
integrations-secrets-scope-everywhere = Every Project and Workspace on this computer.
# What a Project's Secret reaches.
integrations-secrets-scope-project = Every Workspace in this Project.
# What a Workspace's Secret reaches.
integrations-secrets-scope-workspace = Only the selected Workspace.
# The empty list of machine identities.
integrations-secrets-no-identities = No machine identities yet
# The add row's name once an identity is listed.
integrations-secrets-another-identity = Another machine identity
# The add dialog's line: what a machine identity is for.
integrations-secrets-add-identity-line = A machine identity lets Ensemblr read your Projects' secrets from Infisical on this computer, when a terminal or script starts.
# Under the client secret field.
integrations-secrets-secret-once = It is sent once and never shown again.

# What removing a Machine Identity does, inside a Fleet.
integrations-secrets-remove-line-fleet = It is removed from every Machine in your Fleet. Projects linked through it stop getting their secrets until you add it again.

# What deleting a shared row does.
integrations-secrets-delete-line-fleet = Its value goes from every Machine in your Fleet and can't be brought back.

# Under a Secret row the Fleet has.
integrations-secrets-stored-shared = Shared with your Fleet. The value stays hidden.

# Under a Secret row marked to stay on this Machine.
integrations-secrets-stored-only-here = Only on this Machine. The value stays hidden.

# Switch on a Secret row: keep it off the Fleet.
integrations-secrets-only-here = Only on this Machine

# Before a marked row replaces the Fleet's row of that name.
integrations-secrets-share-question = Share { $name } with your Fleet?

# Body of that question.
integrations-secrets-share-line = Your Fleet already has a row with this name. This value replaces it on every Machine.

# Confirms sharing the row.
integrations-secrets-share-ok = Share
