## What a settings.toml or config.json diagnostic says under a Repository pane's row. Values are written as the file holds them, JSON quotes and all.

# A settings.toml row that Ensemblr ignored; $problem is one of the clauses below, ending without a full stop.
config-diag-ignored = 已略過：{ $problem }。

# config.json can't be read as JSON; $line and $column locate the error.
config-diag-unparseable = 無法剖析 config.json（第 { $line } 行，第 { $column } 欄）

# The schema version in config.json is newer or unknown; $version is the value as the file holds it.
config-diag-unsupported-schema-version = Ensemblr 不支援結構描述版本 { $version }，所有設定將使用預設值

# A key that is not a setting.
config-diag-unknown-key = Ensemblr 無法辨識此鍵

# The value is not one the setting takes.
config-diag-invalid-value = 此設定不接受這個值

# A setting that takes a fixed set of values; $choices is a quoted list such as "a", "b" or "c".
config-diag-expected-choice = 應為 { $choices }

# The quoted choices joined: $rest is a comma-separated list, $last the final choice.
config-diag-choice-list = { $rest } 或 { $last }

# A required key is missing; $key is its name.
config-diag-missing-required = 需要 { $key }

# A text setting that was left empty.
config-diag-empty-value = 應輸入文字

# A Run script without a command.
config-diag-run-script-without-command = 執行指令碼需要指令

# Two Run scripts claim to be the default.
config-diag-second-default = 已有另一個預設的執行指令碼

# A number outside its range; $min and $max are the bounds.
config-diag-out-of-range = 應為 { $min } 至 { $max } 之間的整數

# A setting the managed settings lock without giving it a value.
config-diag-locked-without-value = 受管理的設定已鎖定此項目，但未指定值，因此保留 config.json 中的值

# A tool name that is not an MCP tool; the pattern mcp__<server>__<tool> stays as written.
config-diag-tool-not-mcp = 應為 MCP 工具，格式為 mcp__<server>__<tool>

# The value has the wrong type: what the setting expects.
config-diag-expected-string = 應為引號括住的文字
config-diag-expected-boolean = 應為 true 或 false
config-diag-expected-number = 應為數字
config-diag-expected-array = 應為清單
config-diag-expected-table = 應為物件

# The value is badly formed: what the setting expects. The examples stay as written.
config-diag-format-uri = 應為 https://example.com 這類位址
config-diag-format-date-time = 應為 2026-10-24T14:02:00Z 這類日期和時間
config-diag-format-env-name = 名稱須由英文字母、數字和 _ 組成，且不得以數字開頭
