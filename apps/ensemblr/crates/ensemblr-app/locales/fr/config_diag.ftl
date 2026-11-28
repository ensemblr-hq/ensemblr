## What a settings.toml or config.json diagnostic says under a Repository pane's row. Values are written as the file holds them, JSON quotes and all.

# A settings.toml row that Ensemblr ignored; $problem is one of the clauses below, ending without a full stop.
config-diag-ignored = Ignoré : { $problem }.

# config.json can't be read as JSON; $line and $column locate the error.
config-diag-unparseable = config.json n'est pas analysable (ligne { $line }, colonne { $column })

# The schema version in config.json is newer or unknown; $version is the value as the file holds it.
config-diag-unsupported-schema-version = la version de schéma { $version } n'est pas lue par Ensemblr, donc chaque réglage garde sa valeur par défaut

# A key that is not a setting.
config-diag-unknown-key = Ensemblr ne connaît pas cette clé

# The value is not one the setting takes.
config-diag-invalid-value = ce n'est pas une valeur que ce réglage accepte

# A setting that takes a fixed set of values; $choices is a quoted list such as "a", "b" or "c".
config-diag-expected-choice = attendu : { $choices }

# The quoted choices joined: $rest is a comma-separated list, $last the final choice.
config-diag-choice-list = { $rest } ou { $last }

# A required key is missing; $key is its name.
config-diag-missing-required = il lui faut { $key }

# A text setting that was left empty.
config-diag-empty-value = du texte est attendu

# A Run script without a command.
config-diag-run-script-without-command = un script d'exécution a besoin d'une commande

# Two Run scripts claim to be the default.
config-diag-second-default = un autre script d'exécution est déjà celui par défaut

# A number outside its range; $min and $max are the bounds.
config-diag-out-of-range = un nombre entier de { $min } à { $max } est attendu

# A setting the managed settings lock without giving it a value.
config-diag-locked-without-value = les réglages gérés le verrouillent sans lui donner de valeur, il garde donc celle de config.json

# A tool name that is not an MCP tool; the pattern mcp__<server>__<tool> stays as written.
config-diag-tool-not-mcp = un outil MCP est attendu, mcp__<server>__<tool>

# The value has the wrong type: what the setting expects.
config-diag-expected-string = du texte entre guillemets est attendu
config-diag-expected-boolean = true ou false est attendu
config-diag-expected-number = un nombre est attendu
config-diag-expected-array = une liste est attendue
config-diag-expected-table = un objet est attendu

# The value is badly formed: what the setting expects. The examples stay as written.
config-diag-format-uri = une adresse comme https://example.com est attendue
config-diag-format-date-time = une date et une heure comme 2026-10-24T14:02:00Z sont attendues
config-diag-format-env-name = un nom de lettres, de chiffres et de _ ne commençant pas par un chiffre est attendu
