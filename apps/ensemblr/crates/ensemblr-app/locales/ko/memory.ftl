## Settings, Memory: what agents remember (ADR 0318).

# Label of the Shared memory switch.
memory-switch = 공유 메모리

# Under that label: what the switch does.
memory-switch-line = Claude Code, Codex, Pi가 플릿 전체에서 하나의 메모리를 함께 써요. 끄면 각자 자신의 메모리를 다시 써요.

# Under the switch while it is off.
memory-restart = 이미 실행 중인 채팅은 다시 시작할 때까지 계속 사용해요.

# On a repository’s page while the switch is off.
memory-off = 공유 메모리가 꺼져 있어요.

# In place of an empty list under All repositories while the switch is off.
memory-nothing = 아직 아무것도 없어요.

# Button that adds a memory.
memory-add = 추가

# Title of the dialog that adds a memory.
memory-add-title = 메모리 추가

# Title of the dialog that edits a memory.
memory-edit-title = 메모리 편집

# Button that saves the dialog.
memory-save = 저장

# Label of the field with one line that says what to remember.
memory-summary = 요약

# What the empty Summary field shows.
memory-summary-hint = 에이전트가 무엇을 기억해야 하나요?

# Label of the field with the memory’s full text.
memory-details = 세부 정보(선택)

# What the empty Details field shows.
memory-details-hint = 에이전트가 또 알아야 할 것이 있나요?

# Label of the picker of where a memory applies.
memory-place = 적용 범위

# A group title and a choice: memories that every repository gets.
memory-all = 모든 저장소

# The choice and the timeline word for the repository at hand.
memory-this-repository = 이 저장소

# On a repository’s page while no repository is picked.
memory-no-repository = 선택한 저장소가 없어요.

# Shown before the list arrives.
memory-loading = 불러오는 중…

# Menu item that opens the edit dialog.
memory-edit = 편집

# Menu item and button that moves memories elsewhere.
memory-move = 옮기기…

# Menu item and button that deletes a memory.
memory-delete = 삭제

# Title of the question before a memory is deleted.
memory-delete-title = 이 메모리를 삭제할까요?

# What a screen reader calls a row’s menu button. $name is the memory’s summary.
memory-actions-for = { $name } 작업

# Why a change failed.
memory-failure-gone = 이 메모리는 삭제되었거나 옮겨졌어요.

# Why a save failed.
memory-failure-description = 요약은 1,000자 이하의 한 줄이어야 해요.

# Why a save failed.
memory-failure-text = 세부 정보는 16KB를 넘을 수 없어요.

# Why a save failed.
memory-failure-secret = 비밀 값이나 토큰이 들어 있는 것 같아요. 지운 뒤 다시 저장해 주세요.

# Shown in place of the list when nothing is remembered there.
memory-empty = 아직 아무것도 없어요. 에이전트를 바로잡거나 계속 지킬 규칙을 알려 주면 여기에 저장돼요.

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = 미정리

# Under the Unsorted title: where these came from, and that sorting them is optional.
memory-unsorted-line = 어떤 저장소와도 맞지 않는 예전 Claude Code 폴더에서 가져온 것이에요. 에이전트가 검색하면 찾을 수 있으니 여기에 두어도 돼요.

# The same line while the Shared memory switch is off.
memory-unsorted-line-off = 어떤 저장소와도 맞지 않는 예전 Claude Code 폴더에서 가져온 것이에요.

# Button on the Unsorted row. $count is how many memories it holds.
memory-count = 메모리 { $count }개

# Who saved a row and when: $who is a product name such as Claude Code, or memory-you; $when such as "2 days ago".
memory-by = { $who }, { $when }

# The user, as the one who saved a memory.
memory-you = 나

# Who saved a row that was brought in from a Harness’s own memory files.
memory-imported = 가져옴

# Shown when the daemon that keeps the memories doesn’t answer.
memory-unanswered = Ensemblr 데몬이 응답하지 않아 메모리를 읽거나 바꿀 수 없어요.

# What a screen reader calls a group’s Move to… button. $folder is its name.
memory-move-folder = { $folder } 전부 옮기기
