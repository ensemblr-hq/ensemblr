## Connectors: Settings' section, the Task's popover, a Project's and an Automation's list, and the Ensemblr Bridge.

# Settings' Connectors section, the line under its title.
connectors-intro = 작업에서 사용할 도구는 커넥터로 제공돼요. 허용된 커넥터는 모든 접근 수준에서 작동해요.

# Settings, under the defaults' title: what the three settings do.
connectors-defaults-line = 프로젝트, 자동화 또는 작업에서 별도로 설정하지 않으면 모든 작업에 적용돼요.

# Settings, before any Claude Code session has reported its servers.
connectors-empty = 작업을 시작하고 에이전트가 커넥터 목록을 보내면 여기에 표시돼요.

# Settings, on a computer without Claude Code.
connectors-no-claude-code = 이 컴퓨터에 Claude Code가 설치되지 않아 Claude Code와 claude.ai의 커넥터가 꺼져 있어요. 커넥터를 사용하려면 Claude Code를 설치하세요.

# Under a Program on this computer that isn't Off.
connectors-program-warning = 이 컴퓨터에서 사용자 권한으로 실행돼요. 모든 접근 수준의 작업에서 이 커넥터를 통해 파일에 접근할 수 있어요.

# Under a Connector that needs signing in. The command stays as it is.
connectors-sign-in = Claude Code에서 `/mcp`로 로그인하세요.

# Under a Codex app that needs signing in. The command stays as it is.
connectors-codex-sign-in = `codex login`으로 Codex에 로그인하세요.

# Shown when Concierge's background service is older than the app.
connectors-unsupported = Concierge의 백그라운드 서비스가 이 앱보다 이전 버전이에요. 커넥터를 보려면 서비스를 다시 시작하세요.

# The row for every Connector a scope doesn't name.
connectors-others = 기타 커넥터

# The Task's Connectors popover, under the list. $agent is Claude Code or Codex.
connectors-task-note = 커넥터를 더 열기만 하면 이번 응답 차례가 끝날 때까지 기다리고, 그 밖의 변경은 이 작업의 { $agent } 실행을 바로 중지해요. 다음 메시지를 보내면 다시 시작해요.

# The Automation editor's Connectors section.
connectors-automation-line = 각 실행에 적용돼요. 필요한 커넥터만 사용하려면 기타 커넥터를 끄세요.

# A Project's Connectors list, under its title.
connectors-project-line = 작업에서 별도로 설정하지 않으면 이 프로젝트의 모든 작업에 적용돼요. 변경 사항은 각 작업의 에이전트가 다음에 시작될 때 적용돼요.

# Tooltip on the Allowed choice.
connectors-hint-allowed = 에이전트가 커넥터를 사용하며 작업의 승인 모드가 적용돼요

# Tooltip on the Ask first choice.
connectors-hint-ask-first = 자동 모드에서도 호출할 때마다 먼저 물어요

# Tooltip on the Off choice.
connectors-hint-off = 에이전트가 이 커넥터를 사용할 수 없어요

# Where a Connector comes from, quiet text on its row. $plugin is the plugin's name.
connectors-origin-plugin = { $plugin } 플러그인

# Under a Connector that didn't start.
connectors-couldnt-connect = 연결하지 못했어요. 다음 작업에서 Concierge가 다시 시도해요.

# A Connector's status, next to a dot.
connectors-status-connected = 연결됨

# A Connector's status, next to a dot.
connectors-status-needs-sign-in = 로그인 필요

# A Connector's status, next to a dot.
connectors-status-didnt-start = 시작하지 못함

# A Connector's status, next to a dot.
connectors-status-starting = 시작 중

# A Connector's status when the Codex app turned it off.
connectors-status-off-in-codex = Codex에서 꺼짐

# A Connector's status when Claude Code turned it off.
connectors-status-off-in-claude-code = Claude Code에서 꺼짐

# How many tools a Connector offers, on its row. $count is a number.
connectors-tools = { $count ->
    [0] 도구 없음
   *[other] 도구 { $count }개
}

# Where a Program runs, on its row. $location is a command, shown in code.
connectors-location-runs = `{ $location }` 실행

# Where an online service or app is, on its row. $location is a URL, shown in code.
connectors-location-at = 위치 `{ $location }`

# Tag on a tool that only reads.
connectors-hint-read-only = 읽기 전용

# Tag on a tool that can delete things.
connectors-hint-can-delete = 삭제 가능

# How many Connectors a Task gets, in the Task's header button. $count is a number.
connectors-count = { $count ->
    [0] 커넥터 없음
   *[other] 커넥터 { $count }개
}

# The first choice of a Connector's setting picker.
connectors-default = 기본값

# A Connector's picker button while it follows the default. $setting is Allowed, Ask first or Off.
connectors-default-shown = 기본값 · { $setting }

# Under the Default choice. $setting is Allowed, Ask first or Off.
connectors-default-detail = 기본값 따르기 (현재 { $setting })

# The Other Connectors row, under its title.
connectors-others-line = 위에서 설정하지 않은 커넥터와 나중에 추가되는 커넥터에 적용돼요.

# Other Connectors' first choice.
connectors-follow-default = 기본값 따르기

# Under the first choice of Other Connectors.
connectors-follow-default-detail = 이 목록에 설정이 없을 때와 마찬가지로 각 커넥터에 기본값이 적용돼요

# Under the Off choice of Other Connectors.
connectors-off-others-detail = 위에서 설정한 커넥터만 사용하며 나중에 추가되는 커넥터는 꺼져요

# Title of a Project's Connectors dialog. $name is the Project's name.
connectors-project-title = '{ $name }' 커넥터

# Title of the Task header's Connectors popover.
connectors-task-title = 이 작업의 커넥터

# Button in that popover; opens Settings. Keep it short.
connectors-defaults-button = 기본값…

# Tooltip on that button.
connectors-defaults-tip = 설정에서 커넥터 열기

# Button that restarts Concierge's background service.
connectors-restart-service = 서비스 다시 시작

# Tooltip on that button.
connectors-restart-service-tip = 실행 중인 작업이 끝나면 Concierge 백그라운드 서비스를 다시 시작해요

## The Ensemblr Bridge Connector.

# The Bridge row, while it is Off.
connectors-ensemblr-off-unless = 직접 켜기 전에는 꺼져 있어요.

# The Bridge row, while it isn't Off.
connectors-ensemblr-warning = 이 컴퓨터에서 샌드박스 없이 실행되는 Ensemblr 에이전트를 시작하고 제어해요. 모든 접근 수준의 작업에서 이 커넥터를 통해 저장소를 변경할 수 있어요.

# Label of the Bridge Task picker.
connectors-ensemblr-bridge-label = Ensemblr 메시지를 받을 작업

# Under the picker while a Task takes the messages.
connectors-ensemblr-bridge-hint = Ensemblr 에이전트의 메시지는 그 에이전트의 세션 트리를 시작했거나 마지막으로 조종한 작업으로 가요. Bridge 작업은 나머지만 작업이 비었을 때 받고, 다음 응답 차례를 시작해요.

# Under the Bridge Task picker while that Task's Ensemblr Connector is Off.
connectors-ensemblr-bridge-off = 이 작업에서는 Ensemblr 커넥터가 꺼져 있어 메시지를 받지 않아요. 켤 때까지 메시지는 Ensemblr의 알림이 돼요.

# Above the Composer while Ensemblr waits for the user to confirm a write.
connectors-ensemblr-confirming = Ensemblr에서 확인을 요청하고 있어요. Ensemblr를 열어 답해 주세요.

# Under the picker while no Task takes the messages.
connectors-ensemblr-no-bridge-hint = Ensemblr 에이전트의 메시지는 그 에이전트의 세션 트리를 시작했거나 마지막으로 조종한 작업으로 가요. Bridge 작업이 없으면 아무도 받지 않은 메시지는 Ensemblr에 알림으로 저장돼요.

# The picker's choice of no Task.
connectors-ensemblr-none = 없음

# Under that choice.
connectors-ensemblr-none-detail = 어떤 작업도 받지 않는 메시지의 대체 경로만 꺼요

# The picker's button for a Task this computer doesn't list.
connectors-ensemblr-unknown-task = 목록에 없는 작업

# Starts the notice when a pick is refused.
connectors-ensemblr-bridge-refused = Ensemblr 메시지를 받을 작업을 바꾸지 못했어요

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-running = Ensemblr 실행 중

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-running = Ensemblr가 실행 중이 아니에요

# Status of the Ensemblr Bridge in Settings. $ensemblr and $concierge are version numbers.
connectors-ensemblr-version-mismatch = Ensemblr 버전({ $ensemblr })과 Concierge 버전({ $concierge })이 같아야 해요. 두 앱을 모두 업데이트하세요.

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-answering = Ensemblr가 응답하지 않았어요

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-untrusted = 보안을 위해 Ensemblr 연결이 차단됐어요

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-running = 실행 중

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-not-running = 실행 중 아님

## The composer's Ensemblr Bridge button and its menu.

# The menu's text under its title.
connectors-bridge-about = 이 작업의 Claude는 여기에 연결한 Ensemblr 프로젝트에서만 Ensemblr 에이전트를 시작하고 제어할 수 있어요.

# The menu's setting label.
connectors-bridge-setting-label = 이 작업에 적용

# The menu, while the Task links Projects and the Bridge is Off.
connectors-bridge-off-with-links = 이 작업의 Ensemblr 브리지가 꺼져 있어 Claude가 아직 이 프로젝트에 접근할 수 없어요.

# The button's text beside the e: the first Project and how many more. $first is a name, $count a number.
# Same as English.
connectors-bridge-label-more = { $first } +{ $count }

# The button's text while the Bridge is Off. $label is a name, or a name and a count.
connectors-bridge-label-off = { $label } · 끔

# Tooltip on the button when the Task links nothing. $no_links is the sentence about linking a Project.
connectors-bridge-tip-no-links = Ensemblr 브리지. { $no_links }

# Tooltip while the Bridge is Off. $names lists Projects.
connectors-bridge-tip-off = 이 작업의 Ensemblr 브리지가 꺼져 있어요. { $names } 프로젝트에 접근하려면 브리지를 켜세요.

connectors-bridge-tip-pending = { $names }에 연결되어 있습니다.

# Tooltip while Ensemblr isn't running. $word says how Ensemblr is; $names lists Projects.
connectors-bridge-tip-not-running = { $word }. Ensemblr가 실행되면 이 작업에서 { $names } 프로젝트에 접근할 수 있어요.

# Tooltip while every call asks first. $names lists Projects.
connectors-bridge-tip-ask-first = 이 작업의 Claude는 먼저 확인을 받은 뒤 Ensemblr를 통해 { $names } 프로젝트에서 작업할 수 있어요.

# Tooltip while the Bridge is on. $names lists Projects.
connectors-bridge-tip-on = 이 작업의 Claude는 Ensemblr를 통해 { $names } 프로젝트에서 작업할 수 있어요.

# Two or three Project names. $first is a comma-separated list, $last the final name.
connectors-bridge-names-few = { $first } 및 { $last }

# More than three Project names. $shown is a comma-separated list, $count the rest.
connectors-bridge-names-more = { $shown } 외 { $count }개

## Linking Ensemblr Projects to a Concierge Project or Task.

# Title of the Project screen's section.
connectors-links-section-title = Ensemblr 프로젝트

# Under that title.
connectors-links-project-line = 이 프로젝트의 모든 작업은 각 작업에 직접 연결한 Ensemblr 프로젝트와 함께, 여기에 나열된 프로젝트에도 Ensemblr 브리지를 통해 접근할 수 있어요.

# Tag on a linked Project this computer doesn't have.
connectors-links-not-here = 이 컴퓨터에 없음

# Tooltip on a Project linked by the Task's own Project.
connectors-links-from-project = 이 작업의 프로젝트에서 연결했어요. 해당 프로젝트에서 변경하세요.

# Quiet tag on such a row. Keep it short.
connectors-links-from-project-note = 프로젝트에서 연결함

# What a Task's row both it and its Project link says after its name.
connectors-links-both-note = 작업과 프로젝트

# Shown when nothing is linked.
connectors-links-no-links = 사용할 Ensemblr 프로젝트를 연결하세요.

# Shown when Ensemblr has no Projects.
connectors-links-no-projects = Ensemblr에 아직 프로젝트가 없어요.

# Shown while the list loads.
connectors-links-loading = Ensemblr 프로젝트를 읽는 중…

# Starts the notice when reading the list failed.
connectors-links-couldnt-read = Ensemblr 프로젝트를 읽지 못했어요

# Retry button after a failed read. Keep it short.
connectors-links-try-again = 다시 시도

# The tip of the button that reads Ensemblr's Projects again, to find one added since.
connectors-links-refresh = Ensemblr 프로젝트 새로고침

# Starts the notice when a change was refused.
connectors-links-refused = 연결된 Ensemblr 프로젝트를 변경하지 못했어요

# Placeholder of the search field.
connectors-links-search = Ensemblr 프로젝트 연결…

# Shown when a search finds nothing.
connectors-links-no-match = 일치하는 다른 Ensemblr 프로젝트가 없어요.

# Tooltip on a linked Project's remove button.
connectors-links-unlink = 연결 해제

# Screen reader label of that button. $name is the Project's name.
connectors-links-unlink-named = { $name } 연결 해제

# The tip of the remove button on such a row.
connectors-links-unlink-own = 작업의 연결을 제거합니다. 프로젝트의 연결은 그대로 남아요.

# The accessible name of that button.
connectors-links-unlink-own-named = 이 작업의 { $name } 연결 제거

# Under the offered Projects when more match. $count is a number.
connectors-links-more = { $count }개 더 있어요. 검색어를 입력해 찾으세요.

# Why no new link can be picked while Ensemblr and Concierge versions differ. $word says how Ensemblr is.
connectors-links-unavailable-mismatch = { $word }. 그다음 다른 Ensemblr 프로젝트를 연결할 수 있어요.

# Why no new link can be picked while Ensemblr is blocked. $word says how Ensemblr is.
connectors-links-unavailable-untrusted = { $word }. 자세한 이유는 설정에서 확인하세요.

# Why no new link can be picked while Ensemblr is closed or silent. $word says how Ensemblr is.
connectors-links-unavailable-open-it = { $word }. Ensemblr를 열면 다른 프로젝트를 연결할 수 있어요.

# A Connector's kind: a service reached over the internet. Keep it short.
connectors-kind-online-service = 온라인 서비스

# A Connector's kind: an app installed on this computer. Keep it short.
connectors-kind-app-on-this-computer = 이 컴퓨터의 앱

# A Connector's kind: a program that runs on this computer. Keep it short.
connectors-kind-program-on-this-computer = 이 컴퓨터의 프로그램
