## The Connectors panel's words (ADR 0145): the trigger's tooltip, the panel's heading and note, each group's name, each status, and why a setting can't change.

# The panel's heading.
agent-connectors-heading = 이 세션의 커넥터
# What the settings do, under the heading.
agent-connectors-about = '끔'에서는 에이전트가 도구를 사용할 수 없어요. '먼저 묻기'에서는 호출할 때마다 승인을 요청해요. 변경 사항은 이 세션의 다음 도구 호출부터 적용돼요.
# The list when the Harness loads none.
agent-connectors-none = { $harness } 하네스에서 이 세션에 불러온 커넥터가 없어요.
# The list before the daemon said which Connectors the Session gets.
agent-connectors-listing = 세션을 시작하면 커넥터가 표시돼요.
# Under a list read from the repository, before the Harness reported.
agent-connectors-rest-later = 세션을 시작하면 사용자 설정의 커넥터가 표시돼요.
# The trigger's tooltip: how many the Session gets, once listed. Case: none.
agent-connectors-count-tip-none = 이 세션의 커넥터
# A group's name, by where its Connectors come from. Case: project.
agent-connectors-source-project = 이 저장소의 .mcp.json
# A group's name, by where its Connectors come from. Case: local.
agent-connectors-source-local = 이 저장소의 사용자 설정
# A group's name, by where its Connectors come from. Case: user.
agent-connectors-source-user = 사용자 Claude Code 설정
# A group's name, by where its Connectors come from. Case: plugin.
agent-connectors-source-plugin = 플러그인
# A group's name, by where its Connectors come from. Case: claude-ai.
# Same as English.
agent-connectors-source-claude-ai = claude.ai
# A group's name, by where its Connectors come from. Case: managed.
agent-connectors-source-managed = 소속 조직
# A group's name, by where its Connectors come from. Case: codex.
agent-connectors-source-codex = 사용자 Codex 설정
# A group's name, by where its Connectors come from.
agent-connectors-source-other = 기타
# A kind, in the icon's tooltip. Case: program-on-this-computer.
agent-connectors-kind-program-on-this-computer = 이 컴퓨터의 프로그램
# A kind, in the icon's tooltip. Case: app-on-this-computer.
agent-connectors-kind-app-on-this-computer = 이 컴퓨터의 앱
# A kind, in the icon's tooltip. Case: online-service.
agent-connectors-kind-online-service = 온라인 서비스
# A status, under the title, for one that isn't connected.
agent-connectors-status-failed-with-error = 시작 실패 ({ $error })
# A status, under the title, for one that isn't connected. Case: needs-auth.
agent-connectors-status-needs-auth = 로그인 필요
# A status, under the title, for one that isn't connected. Case: pending.
agent-connectors-status-pending = 시작 중
# A status, under the title, for one that isn't connected. Case: disabled.
agent-connectors-status-disabled = 하네스 설정에서 꺼짐
# A status, under the title, for one that isn't connected. Case: unknown.
agent-connectors-status-unknown = 세션을 시작하면 상태가 표시돼요
# Why a setting can't change, for `agent`'s Connectors.
agent-connectors-locked-harness-skips-gate = { $harness } 하네스는 일부 도구를 Ensemblr의 확인 없이 실행하므로 여기서 설정할 수 없어요.
# What each setting does, in its picker.
agent-connectors-allowed-does = 워크스페이스의 권한 모드에 따라 도구 실행
# Ask first.
agent-connectors-ask-first-does = 권한 모드와 관계없이 호출할 때마다 승인 필요
# Off.
agent-connectors-off-does = 커넥터는 시작되지만 도구 호출은 차단

# The trigger's tooltip: how many the Session gets, once listed.
agent-connectors-count-tip = 이 세션의 커넥터 { $count }개

# How many tools, after the title.
agent-connectors-tools = 도구 { $count }개

# A status, under the title, for a Connector that didn't start, when no error is known.
agent-connectors-status-failed = 시작 실패
