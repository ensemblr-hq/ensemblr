## Settings, Memory: what agents remember (ADR 0318).

# Over the list in Settings, Memory, while the Shared memory switch is off.
memory-off = 공유 메모리가 꺼져 있어요. 에이전트는 자체 메모리를 사용하고, 여기 있는 내용을 읽거나 바꾸지 않아요.

# Button that adds a memory.
memory-add = 추가

# Title of the dialog that adds a memory.
memory-add-title = 메모리 추가

# Title of the dialog that edits a memory.
memory-edit-title = 메모리 편집

# Button that saves the dialog.
memory-save = 저장

# Label of the field with a short name of the memory.
memory-name = 이름

# Label of the picker of the kind of memory.
memory-type = 유형

# Label of the field with one line about the memory.
memory-description = 설명

# Label of the field with the memory’s full text.
memory-text = 내용

# Label of the picker of where a memory applies.
memory-place = 적용 범위

# A group title and a choice: memories that every repository gets.
memory-all = 모든 저장소

# Shown before the list arrives.
memory-loading = 불러오는 중…

# Group title when the repository’s Project was removed.
memory-removed-project = 삭제한 프로젝트

# Menu item that opens the edit dialog.
memory-edit = 편집

# Menu item and button that moves memories elsewhere.
memory-move = 옮기기…

# Menu item and button that deletes a memory.
memory-delete = 삭제

# Title of the question before a memory is deleted.
memory-delete-title = 이 메모리를 삭제할까요?

# Button that moves the memories.
memory-move-button = 옮기기

# What a picker shows before a place is chosen.
memory-choose = 선택…

# A type of memory: about the user.
memory-kind-user = 나에 대해

# A type of memory: how to work, from a correction.
memory-kind-feedback = 피드백

# A type of memory: about the work in a repository.
memory-kind-project = 프로젝트

# A type of memory: where to look something up.
memory-kind-reference = 참고 자료

# A row’s second line: $kind is the type, $by who saved it.
memory-row-line = { $kind } · { $by }

# What a screen reader calls a row’s menu button. $name is the memory’s name.
memory-actions-for = { $name } 작업

# Title of the Move dialog. $count is how many memories move.
memory-move-title = 메모리 { $count }개 옮기기

# Why a change failed.
memory-failure-gone = 이 메모리는 삭제되었거나 옮겨졌어요.

# Why a save failed.
memory-failure-name = 이름은 255자 이하의 한 줄이어야 해요.

# Why a save failed.
memory-failure-description = 설명은 1,000자 이하의 한 줄이어야 해요.

# Why a save failed.
memory-failure-text = 내용은 비워 둘 수 없고 16KB를 넘을 수 없어요.

# Why a save failed.
memory-failure-secret = 비밀 값이나 토큰이 들어 있는 것 같아요. 지운 뒤 다시 저장해 주세요.

# Shown in place of the list when nothing is remembered for all repositories.
memory-empty-all = 모든 저장소에 적용되는 메모리가 아직 없어요. 에이전트를 바로잡거나 계속 지킬 규칙을 알려 주면 여기에 저장돼요.

# Shown in place of the list when nothing is remembered about this repository.
memory-empty-repository = 이 저장소에 대한 메모리가 아직 없어요.

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = 미정리

# Under the Unsorted title.
memory-unsorted-line = 에이전트가 검색하면 찾을 수 있으니 정리하지 않아도 돼요.

# Button on the Unsorted row. $count is how many memories it holds.
memory-count = 메모리 { $count }개

# What follows deleting a memory.
memory-delete-line = 에이전트가 더 이상 읽지 않아요.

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
