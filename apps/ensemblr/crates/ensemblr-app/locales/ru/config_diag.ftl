## What a settings.toml or config.json diagnostic says under a Repository pane's row. Values are written as the file holds them, JSON quotes and all.

# A settings.toml row that Ensemblr ignored; $problem is one of the clauses below, ending without a full stop.
config-diag-ignored = Пропущено: { $problem }.

# config.json can't be read as JSON; $line and $column locate the error.
config-diag-unparseable = config.json не разбирается (строка { $line }, столбец { $column })

# The schema version in config.json is newer or unknown; $version is the value as the file holds it.
config-diag-unsupported-schema-version = версия схемы { $version } не поддерживается Ensemblr, поэтому все настройки используют значения по умолчанию

# A key that is not a setting.
config-diag-unknown-key = Ensemblr не знает этот ключ

# The value is not one the setting takes.
config-diag-invalid-value = это значение не подходит для данной настройки

# A setting that takes a fixed set of values; $choices is a quoted list such as "a", "b" or "c".
config-diag-expected-choice = ожидается { $choices }

# The quoted choices joined: $rest is a comma-separated list, $last the final choice.
config-diag-choice-list = { $rest } или { $last }

# A required key is missing; $key is its name.
config-diag-missing-required = нужен ключ { $key }

# A text setting that was left empty.
config-diag-empty-value = ожидается текст

# A Run script without a command.
config-diag-run-script-without-command = у скрипта запуска должна быть команда

# Two Run scripts claim to be the default.
config-diag-second-default = другой скрипт запуска уже назначен по умолчанию

# A number outside its range; $min and $max are the bounds.
config-diag-out-of-range = ожидается целое число от { $min } до { $max }

# A setting the managed settings lock without giving it a value.
config-diag-locked-without-value = управляемые настройки блокируют его, не задавая значения, поэтому остаётся значение из config.json

# A tool name that is not an MCP tool; the pattern mcp__<server>__<tool> stays as written.
config-diag-tool-not-mcp = ожидается MCP-инструмент вида mcp__<server>__<tool>

# The value has the wrong type: what the setting expects.
config-diag-expected-string = ожидается текст в кавычках
config-diag-expected-boolean = ожидается true или false
config-diag-expected-number = ожидается число
config-diag-expected-array = ожидается список
config-diag-expected-table = ожидается объект

# The value is badly formed: what the setting expects. The examples stay as written.
config-diag-format-uri = ожидается адрес вида https://example.com
config-diag-format-date-time = ожидаются дата и время вида 2026-10-24T14:02:00Z
config-diag-format-env-name = ожидается имя из букв, цифр и _, не начинающееся с цифры
