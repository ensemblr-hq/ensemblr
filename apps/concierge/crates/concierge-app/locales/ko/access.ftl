## Access levels, Grants, Approval modes and permission prompts. Access level and Grant names (Sandboxed, Folder access, Home access, Full access, Browser control, Computer use) are glossary terms and arrive as variables.

# The title of the question that comes first when a pick would start Never ask.
access-never-ask-title = 묻지 않음을 사용할까요?

# What the question before Never ask says.
access-never-ask-detail = 묻지 않음을 사용하면 아무도 지켜보지 않는 자동화에서도 에이전트가 확인 없이 파일을 영구 삭제해요. 에이전트가 접근할 수 있는 범위는 접근 수준으로 제한돼요.

# The button that goes ahead with Never ask. The other button is Cancel.
access-never-ask-confirm = 묻지 않음 사용

# The Access level picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-change-note = 접근 수준을 낮추면 이 작업의 { $agent } 실행이 바로 중지되고, 높이면 이번 응답 차례가 끝날 때까지 기다려요. 다음 메시지를 보내면 새 접근 수준으로 다시 시작해요.

# The Grant picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-grant-change-note = 추가 권한을 끄면 이 작업의 { $agent } 실행이 바로 중지되고, 켜면 이번 응답 차례가 끝날 때까지 기다려요. 다음 메시지를 보내면 다시 시작해요.

# Why something that widens a Task's reach can't be chosen while a Task uses the computer: its pointer could choose it.
access-held-back = 작업에서 컴퓨터를 사용 중일 때는 변경할 수 없어요.

# A Grant below its floor, when the floor is the top level. $level is an Access level name.
access-grant-needs-top = { $level } 권한이 필요해요.

# A Grant below its floor, when a higher level also works. $level is an Access level name.
access-grant-needs-higher = { $level } 이상의 권한이 필요해요.

# A Grant only Claude Code can use, in a Task on another agent.
access-grant-needs-claude-code = Claude Code가 필요해요.
# What the Browser control Grant does. $agent is the agent's name.
access-grant-browser = { $agent } 에이전트가 로그인된 실제 브라우저를 사용해요.

# What the Computer use Grant does. $agent is the agent's name.
access-grant-computer = 응답 차례마다 허용하면 { $agent } 에이전트가 화면을 보고 마우스와 키보드를 조작해요.

# What the Sandboxed Access level allows. "Scratch", "Project" and "Memory" are glossary terms.
access-level-sandboxed = 작업 전용 공간과 프로젝트의 디렉터리 및 메모리에 있는 파일만 접근 가능.

# What the Folder access level allows.
access-level-folder = 격리된 셸 및 첨부한 폴더에 접근

# What the Home access level allows.
access-level-home = 시크릿을 제외한 홈 폴더 및 제한 없는 네트워크 접근

# What the Full access level allows.
access-level-full = 격리 없이 사용자 권한으로 실행

# An Access level's description followed by the Grant it would switch off. $note is the description, $grants the Grant names.
access-switches-off = { $note } { $grants } 권한이 꺼져요.

# An Access level's description followed by the reason it can't be chosen. $note is the description, $reason the reason.
# Same as English.
access-level-held-back = { $note } { $reason }

# Two or more names joined into one list. $rest is the earlier names, $last the final one.
access-list-and = { $rest } 및 { $last }

# The Grants button's label with no Grant on.
access-grants-none = 추가 권한 없음

# The Grants button's label with several Grants on. $count is how many.
access-grants-many = 추가 권한 { $count }개

# The history line when Grants changed but none is named.
access-grants-changed = 추가 권한이 변경됐어요.

# The history line when Grants were switched on. $names is the Grant names.
access-grants-on = { $names } 켜짐

# The history line when Grants were switched off. $names is the Grant names.
access-grants-off = { $names } 꺼짐

# The history line when some Grants were switched on and others off.
access-grants-on-off = { $on } 켜짐, { $off } 꺼짐

# The Task header's one button: Access level and Approval mode. Keep it short.
# Same as English.
access-reach = { $level } · { $approval }

# The Task header's one button with at least one Grant on. Keep it short.
# Same as English.
access-reach-grants = { $level } · { $approval } · { $grants }

# The reach menu's row that opens the Access levels. Keep it short.
access-row-level = 접근 수준 · { $level }

# The reach menu's row that opens the Approval modes. Keep it short.
access-row-approval = 승인 모드 · { $approval }

# The reach menu's row that opens the Grants, with none on. Keep it short.
access-row-grants-none = 추가 권한 없음

# The reach menu's row that opens the Grants, with one on. Keep it short.
access-row-grants-one = 추가 권한 · { $grant }

# The reach menu's row that opens the Grants, with several on. Keep it short.
access-row-grants-many = 추가 권한 { $count }개 켜짐

# A permission prompt's sentence when the agent wants to run a command. $agent is the agent's name.
access-asked-bash = { $agent } 에이전트가 명령을 실행하려고 해요

# A permission prompt's sentence when the agent wants to read a file.
access-asked-read = { $agent } 에이전트가 파일을 읽으려고 해요

# A permission prompt's sentence when the agent wants to write a file.
access-asked-write = { $agent } 에이전트가 파일을 쓰려고 해요

# A permission prompt's sentence when the agent wants to change a file.
access-asked-edit = { $agent } 에이전트가 파일을 변경하려고 해요

# A permission prompt's sentence when the agent wants to search the user's files.
access-asked-search-files = { $agent } 에이전트가 파일을 검색하려고 해요

# A permission prompt's sentence when the agent wants to open a web page.
access-asked-web-fetch = { $agent } 에이전트가 웹 페이지를 열려고 해요

# A permission prompt's sentence when the agent wants to search the web.
access-asked-web-search = { $agent } 에이전트가 웹을 검색하려고 해요

# A permission prompt's sentence for a tool with no everyday words. $shown is the tool's name.
access-asked-other = { $agent } 에이전트가 { $shown } 도구를 사용하려고 해요

# Over a permission prompt or Questions: the Subagent that asks, by its Harness, such as "Codex".
access-asker = { $harness } 하위 에이전트
# As above, with a few words on its work, such as "Check the totals".
access-asker-at-work = { $harness } 하위 에이전트: { $description }

# The third answer on a permanent-delete prompt in Auto, when the scope is too long for the button.
access-allow-for-task = 이 작업이 끝날 때까지 허용

# The third answer's button when it names its scope. $what is the program or tool; keep it short.
access-allow-every = 이 작업에서 '{ $what }' 항상 허용

# The third answer's tooltip. $deleter is the deleting program or tool.
access-allow-every-note = 이 작업에서 이후의 '{ $deleter }' 요청을 확인 없이 허용해요.

# How a permission prompt ended: allowed once.
access-outcome-allowed = 허용됨

# How a permission prompt ended: allowed for the rest of the Task. $deleter is the program or tool.
access-outcome-allowed-for-task-named = 이 작업이 끝날 때까지 '{ $deleter }' 허용됨

# How a permission prompt ended: allowed for the rest of the Task, with no program named.
access-outcome-allowed-for-task = 이 작업이 끝날 때까지 허용됨

# How a permission prompt ended: denied.
access-outcome-denied = 거부됨

# How a permission prompt ended: withdrawn.
access-outcome-withdrawn = 철회됨

# An Approval mode's name: Ask. Keep it short.
access-mode-ask = 묻기

# An Approval mode's name: Auto. Keep it short.
access-mode-auto = 자동

# An Approval mode's name: Never ask. Keep it short.
access-mode-never-ask = 묻지 않음

# Why a permission prompt asks: the Task's Approval mode is Ask, so every write, shell command and outbound action needs the user's answer. Shown on the prompt and its line in the history.
access-ask-reason-approval-mode = 승인 모드 '묻기'는 쓰기, 셸 명령, 외부로 나가는 작업을 하기 전에 매번 확인해요.
# Why a permission prompt asks: the action deletes files for good.
access-ask-reason-permanent-delete = 파일을 완전히 삭제해요.
# Why a permission prompt asks: the action goes outside the Task's Access level.
access-ask-reason-outside-access-level = 작업의 접근 수준을 벗어나는 요청이에요.
# Why a permission prompt asks: the Connector the call uses is set to Ask first.
access-ask-reason-connector-asks-first = 이 커넥터는 '먼저 묻기'로 설정되어 있어요.
