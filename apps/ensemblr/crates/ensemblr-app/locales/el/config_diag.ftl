## What a settings.toml or config.json diagnostic says under a Repository pane's row. Values are written as the file holds them, JSON quotes and all.

# A settings.toml row that Ensemblr ignored; $problem is one of the clauses below, ending without a full stop.
config-diag-ignored = Αγνοήθηκε: { $problem }.

# config.json can't be read as JSON; $line and $column locate the error.
config-diag-unparseable = Το config.json δεν αναλύεται (γραμμή { $line }, στήλη { $column })

# The schema version in config.json is newer or unknown; $version is the value as the file holds it.
config-diag-unsupported-schema-version = η έκδοση σχήματος { $version } δεν είναι μία από αυτές που διαβάζει το Ensemblr, γι' αυτό κάθε ρύθμιση χρησιμοποιεί την προεπιλογή της

# A key that is not a setting.
config-diag-unknown-key = Το Ensemblr δεν γνωρίζει αυτό το κλειδί

# The value is not one the setting takes.
config-diag-invalid-value = αυτή η τιμή δεν είναι δεκτή από τη ρύθμιση

# A setting that takes a fixed set of values; $choices is a quoted list such as "a", "b" or "c".
config-diag-expected-choice = αναμένεται { $choices }

# The quoted choices joined: $rest is a comma-separated list, $last the final choice.
config-diag-choice-list = { $rest } ή { $last }

# A required key is missing; $key is its name.
config-diag-missing-required = χρειάζεται το { $key }

# A text setting that was left empty.
config-diag-empty-value = αναμένεται κείμενο

# A Run script without a command.
config-diag-run-script-without-command = ένα σενάριο εκτέλεσης χρειάζεται εντολή

# Two Run scripts claim to be the default.
config-diag-second-default = ένα άλλο σενάριο εκτέλεσης είναι ήδη το προεπιλεγμένο

# A number outside its range; $min and $max are the bounds.
config-diag-out-of-range = αναμένεται ακέραιος αριθμός από { $min } έως { $max }

# A setting the managed settings lock without giving it a value.
config-diag-locked-without-value = οι διαχειριζόμενες ρυθμίσεις το κλειδώνουν χωρίς να του δίνουν τιμή, γι' αυτό κρατά αυτήν που του δίνει το config.json

# A tool name that is not an MCP tool; the pattern mcp__<server>__<tool> stays as written.
config-diag-tool-not-mcp = αναμένεται εργαλείο MCP, mcp__<server>__<tool>

# The value has the wrong type: what the setting expects.
config-diag-expected-string = αναμένεται κείμενο σε εισαγωγικά
config-diag-expected-boolean = αναμένεται true ή false
config-diag-expected-number = αναμένεται αριθμός
config-diag-expected-array = αναμένεται λίστα
config-diag-expected-table = αναμένεται αντικείμενο

# The value is badly formed: what the setting expects. The examples stay as written.
config-diag-format-uri = αναμένεται διεύθυνση όπως https://example.com
config-diag-format-date-time = αναμένεται ημερομηνία και ώρα όπως 2026-10-24T14:02:00Z
config-diag-format-env-name = αναμένεται όνομα από γράμματα, ψηφία και _ που δεν ξεκινά με ψηφίο
