## What a settings.toml or config.json diagnostic says under a Repository pane's row. Values are written as the file holds them, JSON quotes and all.

# A settings.toml row that Ensemblr ignored; $problem is one of the clauses below, ending without a full stop.
config-diag-ignored = Voce ignorata: { $problem }.

# config.json can't be read as JSON; $line and $column locate the error.
config-diag-unparseable = config.json non è valido (riga { $line }, colonna { $column })

# The schema version in config.json is newer or unknown; $version is the value as the file holds it.
config-diag-unsupported-schema-version = Ensemblr non legge la versione { $version } dello schema, quindi ogni impostazione usa il valore predefinito

# A key that is not a setting.
config-diag-unknown-key = Ensemblr non riconosce questa chiave

# The value is not one the setting takes.
config-diag-invalid-value = valore non valido per questa impostazione

# A setting that takes a fixed set of values; $choices is a quoted list such as "a", "b" or "c".
config-diag-expected-choice = valori ammessi: { $choices }

# The quoted choices joined: $rest is a comma-separated list, $last the final choice.
config-diag-choice-list = { $rest } o { $last }

# A required key is missing; $key is its name.
config-diag-missing-required = serve { $key }

# A text setting that was left empty.
config-diag-empty-value = serve del testo

# A Run script without a command.
config-diag-run-script-without-command = uno script di esecuzione richiede un comando

# Two Run scripts claim to be the default.
config-diag-second-default = c’è già uno script di esecuzione predefinito

# A number outside its range; $min and $max are the bounds.
config-diag-out-of-range = serve un numero intero da { $min } a { $max }

# A setting the managed settings lock without giving it a value.
config-diag-locked-without-value = le impostazioni gestite bloccano questa voce senza assegnarle un valore, quindi resta quello di config.json

# A tool name that is not an MCP tool; the pattern mcp__<server>__<tool> stays as written.
config-diag-tool-not-mcp = serve uno strumento MCP, mcp__<server>__<tool>

# The value has the wrong type: what the setting expects.
config-diag-expected-string = serve testo tra virgolette
config-diag-expected-boolean = serve true o false
config-diag-expected-number = serve un numero
config-diag-expected-array = serve un elenco
config-diag-expected-table = serve un oggetto

# The value is badly formed: what the setting expects. The examples stay as written.
config-diag-format-uri = serve un indirizzo come https://example.com
config-diag-format-date-time = serve una data e un’ora come 2026-10-24T14:02:00Z
config-diag-format-env-name = serve un nome con lettere, cifre e _, che non inizi con una cifra
