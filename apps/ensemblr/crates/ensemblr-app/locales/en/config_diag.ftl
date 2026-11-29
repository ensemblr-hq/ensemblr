## What a settings.toml or config.json diagnostic says under a Repository pane's row. Values are written as the file holds them, JSON quotes and all.

# A settings.toml row that Ensemblr ignored; $problem is one of the clauses below, ending without a full stop.
config-diag-ignored = Ignored: { $problem }.

# config.json can't be read as JSON; $line and $column locate the error.
config-diag-unparseable = config.json doesn't parse (line { $line }, column { $column })

# The schema version in config.json is newer or unknown; $version is the value as the file holds it.
config-diag-unsupported-schema-version = schema version { $version } isn't one Ensemblr reads, so every setting uses its default

# A key that is not a setting.
config-diag-unknown-key = Ensemblr doesn't know this key

# The value is not one the setting takes.
config-diag-invalid-value = that isn't a value this setting takes

# A setting that takes a fixed set of values; $choices is a quoted list such as "a", "b" or "c".
config-diag-expected-choice = expected { $choices }

# The quoted choices joined: $rest is a comma-separated list, $last the final choice.
config-diag-choice-list = { $rest } or { $last }

# A required key is missing; $key is its name.
config-diag-missing-required = it needs { $key }

# A text setting that was left empty.
config-diag-empty-value = expected some text

# A Run script without a command.
config-diag-run-script-without-command = a Run script needs a command

# Two Run scripts claim to be the default.
config-diag-second-default = another Run script is already the default

# A number outside its range; $min and $max are the bounds.
config-diag-out-of-range = expected a whole number from { $min } to { $max }

# A setting the managed settings lock without giving it a value.
config-diag-locked-without-value = the managed settings lock this without giving it a value, so it keeps the one config.json gives it

# A tool name that is not an MCP tool; the pattern mcp__<server>__<tool> stays as written.
config-diag-tool-not-mcp = expected an MCP tool, mcp__<server>__<tool>

# The value has the wrong type: what the setting expects.
config-diag-expected-string = expected text in quotes
config-diag-expected-boolean = expected true or false
config-diag-expected-number = expected a number
config-diag-expected-array = expected a list
config-diag-expected-table = expected an object

# The value is badly formed: what the setting expects. The examples stay as written.
config-diag-format-uri = expected an address such as https://example.com
config-diag-format-date-time = expected a date and time such as 2026-10-24T14:02:00Z
config-diag-format-env-name = expected a name of letters, digits and _ that doesn't start with a digit
