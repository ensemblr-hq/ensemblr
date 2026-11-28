## What a settings.toml or config.json diagnostic says under a Repository pane's row. Values are written as the file holds them, JSON quotes and all.

# A settings.toml row that Ensemblr ignored; $problem is one of the clauses below, ending without a full stop.
config-diag-ignored = 無視されました：{ $problem }。

# config.json can't be read as JSON; $line and $column locate the error.
config-diag-unparseable = config.json を解析できません（{ $line }行 { $column } 列）

# The schema version in config.json is newer or unknown; $version is the value as the file holds it.
config-diag-unsupported-schema-version = スキーマバージョン { $version } は Ensemblr が読み取れないため、すべての設定が既定値になります

# A key that is not a setting.
config-diag-unknown-key = このキーは Ensemblr に認識されません

# The value is not one the setting takes.
config-diag-invalid-value = この設定で使える値ではありません

# A setting that takes a fixed set of values; $choices is a quoted list such as "a", "b" or "c".
config-diag-expected-choice = { $choices } のいずれかを指定してください

# The quoted choices joined: $rest is a comma-separated list, $last the final choice.
config-diag-choice-list = { $rest }、{ $last }

# A required key is missing; $key is its name.
config-diag-missing-required = { $key } が必要です

# A text setting that was left empty.
config-diag-empty-value = テキストを指定してください

# A Run script without a command.
config-diag-run-script-without-command = 実行スクリプトにはコマンドが必要です

# Two Run scripts claim to be the default.
config-diag-second-default = 別の実行スクリプトがすでに既定になっています

# A number outside its range; $min and $max are the bounds.
config-diag-out-of-range = { $min } から { $max } までの整数を指定してください

# A setting the managed settings lock without giving it a value.
config-diag-locked-without-value = 管理設定によりロックされていますが値は指定されていないため、config.json の値が使われます

# A tool name that is not an MCP tool; the pattern mcp__<server>__<tool> stays as written.
config-diag-tool-not-mcp = MCP ツール（mcp__<server>__<tool>）を指定してください

# The value has the wrong type: what the setting expects.
config-diag-expected-string = 引用符で囲んだテキストを指定してください
config-diag-expected-boolean = true または false を指定してください
config-diag-expected-number = 数値を指定してください
config-diag-expected-array = リストを指定してください
config-diag-expected-table = オブジェクトを指定してください

# The value is badly formed: what the setting expects. The examples stay as written.
config-diag-format-uri = https://example.com のようなアドレスを指定してください
config-diag-format-date-time = 2026-10-24T14:02:00Z のような日時を指定してください
config-diag-format-env-name = 英字、数字、_ からなり、数字で始まらない名前を指定してください
