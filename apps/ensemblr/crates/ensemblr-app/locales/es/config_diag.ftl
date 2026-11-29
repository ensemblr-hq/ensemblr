## What a settings.toml or config.json diagnostic says under a Repository pane's row. Values are written as the file holds them, JSON quotes and all.

# A settings.toml row that Ensemblr ignored; $problem is one of the clauses below, ending without a full stop.
config-diag-ignored = Se omitió: { $problem }.

# config.json can't be read as JSON; $line and $column locate the error.
config-diag-unparseable = No se pudo interpretar config.json (línea { $line }, columna { $column })

# The schema version in config.json is newer or unknown; $version is the value as the file holds it.
config-diag-unsupported-schema-version = Ensemblr no admite la versión { $version } del esquema. Se usan todos los valores predeterminados

# A key that is not a setting.
config-diag-unknown-key = Ensemblr no reconoce esta clave

# The value is not one the setting takes.
config-diag-invalid-value = este ajuste no admite ese valor

# A setting that takes a fixed set of values; $choices is a quoted list such as "a", "b" or "c".
config-diag-expected-choice = se esperaba { $choices }

# The quoted choices joined: $rest is a comma-separated list, $last the final choice.
config-diag-choice-list = { $rest } o { $last }

# A required key is missing; $key is its name.
config-diag-missing-required = falta { $key }

# A text setting that was left empty.
config-diag-empty-value = se esperaba texto

# A Run script without a command.
config-diag-run-script-without-command = un script de ejecución requiere un comando

# Two Run scripts claim to be the default.
config-diag-second-default = ya hay otro script de ejecución predeterminado

# A number outside its range; $min and $max are the bounds.
config-diag-out-of-range = se esperaba un número entero entre { $min } y { $max }

# A setting the managed settings lock without giving it a value.
config-diag-locked-without-value = la configuración administrada bloquea este ajuste sin asignarle un valor, así que se conserva el de config.json

# A tool name that is not an MCP tool; the pattern mcp__<server>__<tool> stays as written.
config-diag-tool-not-mcp = se esperaba una herramienta MCP, mcp__<server>__<tool>

# The value has the wrong type: what the setting expects.
config-diag-expected-string = se esperaba texto entre comillas
config-diag-expected-boolean = se esperaba true o false
config-diag-expected-number = se esperaba un número
config-diag-expected-array = se esperaba una lista
config-diag-expected-table = se esperaba un objeto

# The value is badly formed: what the setting expects. The examples stay as written.
config-diag-format-uri = se esperaba una dirección como https://example.com
config-diag-format-date-time = se esperaba una fecha y hora como 2026-10-24T14:02:00Z
config-diag-format-env-name = se esperaba un nombre con letras, dígitos y _ que no empiece por un dígito
