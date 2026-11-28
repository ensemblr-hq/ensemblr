## What a settings.toml or config.json diagnostic says under a Repository pane's row. Values are written as the file holds them, JSON quotes and all.

# A settings.toml row that Ensemblr ignored; $problem is one of the clauses below, ending without a full stop.
config-diag-ignored = 已忽略：{ $problem }。

# config.json can't be read as JSON; $line and $column locate the error.
config-diag-unparseable = 无法解析 config.json（第 { $line } 行，第 { $column } 列）

# The schema version in config.json is newer or unknown; $version is the value as the file holds it.
config-diag-unsupported-schema-version = Ensemblr 无法读取架构版本 { $version }，所有设置将使用默认值

# A key that is not a setting.
config-diag-unknown-key = Ensemblr 无法识别此设置项

# The value is not one the setting takes.
config-diag-invalid-value = 此设置不接受该值

# A setting that takes a fixed set of values; $choices is a quoted list such as "a", "b" or "c".
config-diag-expected-choice = 应为 { $choices }

# The quoted choices joined: $rest is a comma-separated list, $last the final choice.
config-diag-choice-list = { $rest } 或 { $last }

# A required key is missing; $key is its name.
config-diag-missing-required = 需要 { $key }

# A text setting that was left empty.
config-diag-empty-value = 应为非空文本

# A Run script without a command.
config-diag-run-script-without-command = 运行脚本需要指定命令

# Two Run scripts claim to be the default.
config-diag-second-default = 已有另一个默认运行脚本

# A number outside its range; $min and $max are the bounds.
config-diag-out-of-range = 应为 { $min } 到 { $max } 之间的整数

# A setting the managed settings lock without giving it a value.
config-diag-locked-without-value = 托管设置锁定了此项，但未提供值，将保留 config.json 中的值

# A tool name that is not an MCP tool; the pattern mcp__<server>__<tool> stays as written.
config-diag-tool-not-mcp = 应为格式为 mcp__<server>__<tool> 的 MCP 工具

# The value has the wrong type: what the setting expects.
config-diag-expected-string = 应为引号内的文本
config-diag-expected-boolean = 应为 true 或 false
config-diag-expected-number = 应为数字
config-diag-expected-array = 应为列表
config-diag-expected-table = 应为对象

# The value is badly formed: what the setting expects. The examples stay as written.
config-diag-format-uri = 应为地址，例如 https://example.com
config-diag-format-date-time = 应为日期和时间，例如 2026-10-24T14:02:00Z
config-diag-format-env-name = 应为不以数字开头且仅含字母、数字和 _ 的名称
