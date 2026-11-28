## What a settings.toml or config.json diagnostic says under a Repository pane's row. Values are written as the file holds them, JSON quotes and all.
# A settings.toml row that Ensemblr ignored; $problem is one of the clauses below, ending without a full stop.
config-diag-ignored = Ignoriert: { $problem }.
# config.json can't be read as JSON; $line and $column locate the error.
config-diag-unparseable = config.json lässt sich nicht lesen (Zeile { $line }, Spalte { $column })
# The schema version in config.json is newer or unknown; $version is the value as the file holds it.
config-diag-unsupported-schema-version = Schemaversion { $version } liest Ensemblr nicht, daher gilt für jede Einstellung der Standardwert
# A key that is not a setting.
config-diag-unknown-key = Ensemblr kennt diesen Schlüssel nicht
# The value is not one the setting takes.
config-diag-invalid-value = das ist kein Wert, den diese Einstellung annimmt
# A setting that takes a fixed set of values; $choices is a quoted list such as "a", "b" or "c".
config-diag-expected-choice = erwartet { $choices }
# The quoted choices joined: $rest is a comma-separated list, $last the final choice.
config-diag-choice-list = { $rest } oder { $last }
# A required key is missing; $key is its name.
config-diag-missing-required = es braucht { $key }
# A text setting that was left empty.
config-diag-empty-value = erwartet Text
# A Run script without a command.
config-diag-run-script-without-command = ein Run-Skript braucht einen Befehl
# Two Run scripts claim to be the default.
config-diag-second-default = ein anderes Run-Skript ist schon der Standard
# A number outside its range; $min and $max are the bounds.
config-diag-out-of-range = erwartet eine ganze Zahl von { $min } bis { $max }
# A setting the managed settings lock without giving it a value.
config-diag-locked-without-value = die verwalteten Einstellungen sperren dies ohne Wert, daher gilt der Wert aus config.json
# A tool name that is not an MCP tool; the pattern mcp__<server>__<tool> stays as written.
config-diag-tool-not-mcp = erwartet ein MCP-Tool, mcp__<server>__<tool>
# The value has the wrong type: what the setting expects.
config-diag-expected-string = erwartet Text in Anführungszeichen
config-diag-expected-boolean = erwartet true oder false
config-diag-expected-number = erwartet eine Zahl
config-diag-expected-array = erwartet eine Liste
config-diag-expected-table = erwartet ein Objekt
# The value is badly formed: what the setting expects. The examples stay as written.
config-diag-format-uri = erwartet eine Adresse wie https://example.com
config-diag-format-date-time = erwartet Datum und Uhrzeit wie 2026-10-24T14:02:00Z
config-diag-format-env-name = erwartet einen Namen aus Buchstaben, Ziffern und _, der nicht mit einer Ziffer beginnt
