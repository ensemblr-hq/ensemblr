## What a settings.toml or config.json diagnostic says under a Repository pane's row. Values are written as the file holds them, JSON quotes and all.

# A settings.toml row that Ensemblr ignored; $problem is one of the clauses below, ending without a full stop.
config-diag-ignored = 무시했어요 ({ $problem }).

# config.json can't be read as JSON; $line and $column locate the error.
config-diag-unparseable = config.json을 해석할 수 없어요 ({ $line }행, { $column }열)

# The schema version in config.json is newer or unknown; $version is the value as the file holds it.
config-diag-unsupported-schema-version = Ensemblr에서 읽을 수 없는 스키마 버전({ $version })이라 모든 설정에 기본값을 사용해요

# A key that is not a setting.
config-diag-unknown-key = Ensemblr가 이 키를 인식하지 못해요

# The value is not one the setting takes.
config-diag-invalid-value = 이 설정에 사용할 수 없는 값이에요

# A setting that takes a fixed set of values; $choices is a quoted list such as "a", "b" or "c".
config-diag-expected-choice = 사용할 수 있는 값: { $choices }

# The quoted choices joined: $rest is a comma-separated list, $last the final choice.
config-diag-choice-list = { $rest } 또는 { $last }

# A required key is missing; $key is its name.
config-diag-missing-required = { $key } 키가 필요해요

# A text setting that was left empty.
config-diag-empty-value = 텍스트가 필요해요

# A Run script without a command.
config-diag-run-script-without-command = 실행 스크립트에는 명령이 필요해요

# Two Run scripts claim to be the default.
config-diag-second-default = 이미 다른 실행 스크립트가 기본값으로 지정되어 있어요

# A number outside its range; $min and $max are the bounds.
config-diag-out-of-range = { $min }~{ $max } 사이의 정수가 필요해요

# A setting the managed settings lock without giving it a value.
config-diag-locked-without-value = 관리 설정에서 값을 지정하지 않고 잠갔으므로 config.json의 값을 유지해요

# A tool name that is not an MCP tool; the pattern mcp__<server>__<tool> stays as written.
config-diag-tool-not-mcp = mcp__<server>__<tool> 형식의 MCP 도구가 필요해요

# The value has the wrong type: what the setting expects.
config-diag-expected-string = 따옴표로 감싼 텍스트가 필요해요
config-diag-expected-boolean = true 또는 false가 필요해요
config-diag-expected-number = 숫자가 필요해요
config-diag-expected-array = 목록이 필요해요
config-diag-expected-table = 객체가 필요해요

# The value is badly formed: what the setting expects. The examples stay as written.
config-diag-format-uri = https://example.com 같은 주소가 필요해요
config-diag-format-date-time = 2026-10-24T14:02:00Z 같은 날짜와 시간이 필요해요
config-diag-format-env-name = 영문자, 숫자, _만 쓸 수 있어요. 첫 글자는 숫자일 수 없어요
