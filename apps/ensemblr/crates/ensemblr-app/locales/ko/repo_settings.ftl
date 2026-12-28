## The Repository Settings panes: Git, Scripts, Actions, Security and the layers behind each value.

# Shown when no Project is picked in the Repository Settings list.
repo-settings-no-project = 설정을 보려면 왼쪽 목록에서 프로젝트를 선택하세요.
# Shown while the Project's settings load.
repo-settings-loading = 프로젝트 설정을 읽는 중…
# Over a pane, when the values come from a Workspace's branch. $branch is the branch name. Keep the `backticks` and the file name.
repo-settings-reading-branch = `{ $branch }` 브랜치의 `.ensemblr/settings.toml`, 이 프로젝트의 개인 설정, config.json에서 값을 가져와요.
# Over a pane, when the values come from the Project's checkout. Keep the `backticks` and the file name.
repo-settings-reading-checkout = 프로젝트 체크아웃의 `.ensemblr/settings.toml`, 이 프로젝트의 개인 설정, config.json에서 값을 가져와요.
# Shown when the Project has no committed settings file. Keep the `backticks` and the file name.
repo-settings-no-file = 프로젝트에 커밋된 `.ensemblr/settings.toml`이 없어 이 프로젝트의 개인 설정과 config.json에서 값을 가져와요.
# Shown when settings.toml doesn't parse. $line and $column say where. Keep the `backticks` and the file name.
repo-settings-unparseable = `.ensemblr/settings.toml`의 { $line }행 { $column }열을 해석할 수 없어요. 오류를 해결할 때까지 파일의 값을 무시하고 파일에 쓰지 않아요.

# A layer's name, as a row says where its value comes from. Keep file names as they are.
# Same as English.
repo-settings-source-worktreeinclude = .worktreeinclude
# Same as English.
repo-settings-source-committed = settings.toml
repo-settings-source-personal = 개인 설정값
repo-settings-source-user-rule = config.json 규칙
# Same as English.
repo-settings-source-user-default = config.json
repo-settings-source-built-in = 기본값

# Where a layered row's effective value comes from, in "In effect: value · from".
repo-settings-in-effect-default = 기본값
repo-settings-in-effect-override = 개인 재정의 값
# What a layered row leads with. $value is the value in effect, $from where it comes from.
repo-settings-in-effect = 적용된 값: { $value } · { $from }

# The small label over the user's own field on a layered row.
repo-settings-your-override = 개인 재정의 값
# Over a Setup or Archive field: it edits the file the repository shares.
repo-settings-script-shared = settings.toml에 공유됨
# The disclosure that hides the list of layers of a key.
repo-settings-layers-hide = 출처 숨기기
# The disclosure that lists every layer of a key. $count is the number of layers.
repo-settings-layers-show = { $count }곳에서 설정됨
# A layer's own name in the list of layers.
repo-settings-layer-yours = 개인 설정
# One layer in that list. $source is the layer's name, $value its value.
# Same as English.
repo-settings-layer-line = { $source }: { $value }
# The layer whose value is in effect, in that list.
repo-settings-layer-line-winning = { $source }: { $value } 적용 중

# A setting's value shown as a word.
repo-settings-value-on = 켬
repo-settings-value-off = 끔
# An empty list of values.
repo-settings-value-nothing = 없음
# How many variables a setting holds. $count is the number.
repo-settings-variables = 변수 { $count }개

# Section titles of the Git pane.
repo-settings-branches = 브랜치
repo-settings-archive-and-merge = 보관 및 병합
repo-settings-upstream = 푸시 및 이슈
repo-settings-new-workspaces = 새 워크스페이스

# Git pane rows: each setting's label, then the line under it.
repo-settings-git-branch-from = 분기 기준
repo-settings-git-branch-from-hint = 새 워크스페이스는 이 브랜치에서 분기해요.
repo-settings-git-branch-prefix = 브랜치 접두어
repo-settings-git-branch-prefix-hint = 워크스페이스에서 만드는 모든 브랜치 이름의 앞에 붙어요.
repo-settings-git-remote = 원격 저장소
repo-settings-git-remote-hint = 워크스페이스가 가져오기와 푸시에 사용하는 원격 저장소예요.
repo-settings-git-delete-branch = 보관 시 브랜치 삭제
repo-settings-git-delete-branch-hint = 워크스페이스를 보관할 때 생성한 로컬 브랜치를 삭제해요. 원격 브랜치는 남아요.
repo-settings-git-archive-after-merge = 병합 후 보관
repo-settings-git-archive-after-merge-hint = 풀 리퀘스트나 병합 요청이 병합된 워크스페이스를 보관해요.
repo-settings-git-update-base = 병합 후 기준 브랜치 업데이트
repo-settings-git-update-base-hint = 병합 시 로컬 기준 브랜치를 패스트포워드해요. 로컬에만 있는 커밋이 있으면 그대로 두어요.
repo-settings-git-set-upstream = 푸시 시 업스트림 설정
repo-settings-git-set-upstream-hint = 새 워크스페이스에서 옵션 없이 git push를 실행하면 브랜치의 업스트림을 설정해요.
repo-settings-git-upstream-issues = 업스트림 이슈
repo-settings-git-upstream-issues-hint = 포크에서는 원본 저장소에서 이슈를 가져와요.
repo-settings-git-files-to-copy = 복사할 파일
repo-settings-git-files-to-copy-hint = 새 워크스페이스에 체크아웃에서 복사할 Git 무시 파일이에요. 패턴은 쉼표로 구분하세요.

# What a text field shows while it is empty and has nothing to fall back to.
repo-settings-not-set = 설정되지 않음
# Branch from's first choice. $branch is the branch the layers below set.
repo-settings-branch-from-default = 기본값({ $branch })
repo-settings-branch-from-default-hint = settings.toml 또는 config.json에서 브랜치를 가져와요.
repo-settings-branch-from-project-default = 프로젝트의 기본 브랜치
repo-settings-branch-from-project-default-hint = 원격 저장소가 기본값으로 지정한 브랜치예요.
# The first choice of a switch a layer below may decide.
repo-settings-follow-on = 기본값(켬)
repo-settings-follow-off = 기본값(끔)
repo-settings-follow = 기본값
repo-settings-follow-hint = settings.toml, config.json 또는 기본값에서 값을 가져와요.
# A switch's own choices.
repo-settings-switch-on = 켬
repo-settings-switch-off = 끔
repo-settings-switch-hint = 이 프로젝트에는 config.json의 값을 사용해요.
repo-settings-committed-switch-hint = 워크스페이스의 settings.toml에 저장해요.

# The Scripts pane: the row that names the Workspace written to, then its line.
repo-settings-writes-to = 저장 위치
repo-settings-writes-to-hint = 변경 사항을 저장할 settings.toml이 있는 워크스페이스예요. 브랜치를 병합하면 프로젝트에 반영돼요.

# A Workspace picker with none chosen.
repo-settings-choose-workspace = 워크스페이스 선택
# The default run script picker with none set.
repo-settings-no-default-script = 없음
# A Workspace in that picker. $branch is its branch name; a long one is cut to 30 characters, so keep this short.
repo-settings-on-branch = { $branch } 브랜치
# Title shown when there is no live Workspace to write scripts onto.
repo-settings-no-workspace-title = 저장할 워크스페이스 없음
# Why there is no Workspace to write to. Keep the `backticks` and the file name.
repo-settings-no-workspace = 스크립트는 워크스페이스의 `.ensemblr/settings.toml`에 저장돼요. 브랜치를 병합하면 프로젝트에 반영돼요. Ensemblr는 프로젝트 자체의 체크아웃에는 쓰지 않아요.
# Button: make a Workspace and stay here to write to it.
repo-settings-new-workspace = 스크립트용 워크스페이스 만들기
# The same button while the Workspace is being made.
repo-settings-creating-workspace = 만드는 중…
# Section title for the lifecycle scripts.
repo-settings-lifecycle = 수명 주기
# The setup script's row: label, then the line under it.
repo-settings-setup = 설정
repo-settings-setup-hint = 워크스페이스를 열 때 실행해요. 설정에 필요한 항목이 그대로면 건너뛰어요.
# The archive script's row: label, then the line under it.
repo-settings-archive = 보관
repo-settings-archive-hint = 워크스페이스를 보관하기 전에 실행해요.
# A command field's empty text.
repo-settings-no-command = 명령 없음
# The run mode row: label, then the line under it.
repo-settings-run-mode = 스크립트 실행 범위
repo-settings-run-mode-hint = 여러 워크스페이스에서 동시에 실행 스크립트를 실행할 수 있는지 정해요.
# A run mode's name, then the line under it.
repo-settings-run-mode-concurrent = 여러 워크스페이스에서 동시에
repo-settings-run-mode-concurrent-hint = 스크립트를 시작해도 다른 워크스페이스에서 계속 실행돼요.
repo-settings-run-mode-nonconcurrent = 한 번에 한 워크스페이스에서
repo-settings-run-mode-nonconcurrent-hint = 스크립트를 시작하면 프로젝트의 다른 워크스페이스에서 실행 중인 실행 스크립트를 중지해요.
# The "run after setup" row: label, then the line under it.
repo-settings-auto-run = 설정 후 실행
repo-settings-auto-run-hint = 설정이 끝나면 기본 실행 스크립트를 시작해요.

# Section title of the Run scripts list.
repo-settings-run-scripts = 실행 스크립트
# The line under that title. "Run tab" is the Dock's tab of that name.
repo-settings-run-scripts-line = 독의 실행 탭이 시작하는 명령이에요.
# Shown when the Project has no run script yet.
repo-settings-no-run-scripts = 아직 실행 스크립트가 없어요.
# A run script's line when it is the default and has places. $places is a comma-separated list of places.
repo-settings-run-script-default-available = 기본 스크립트예요. 사용 가능 위치: { $places }
# A run script's line when it is the default.
repo-settings-run-script-default = 기본 스크립트예요.
# A run script's line. $places is a comma-separated list of places.
repo-settings-run-script-available = 사용 가능 위치: { $places }
# The default script's row: label, then the line under it.
repo-settings-default-script = 기본 스크립트
repo-settings-default-script-hint = 독이 먼저 시작하며 '설정 후 실행'에도 쓰는 스크립트예요.
# The icon picker's tooltip. $icon is the icon's name, such as "Shield check".
repo-settings-icon-tip = 아이콘: { $icon }
# Remove a run script (a button's accessible label). $name is the script's name.
repo-settings-remove = { $name } 제거
# The question before removing a run script. $name is the script's name.
repo-settings-remove-question = { $name } 항목을 제거할까요?
# The remove button.
repo-settings-remove-button = 제거
# Shown when a new script has no name.
repo-settings-needs-name = 스크립트 이름을 입력하세요.
# Shown when a new script has no command.
repo-settings-needs-command = 스크립트가 실행할 명령을 입력하세요.
# Shown when a new script's name is already used.
repo-settings-name-taken = 이 이름의 실행 스크립트가 이미 있어요.
# Shown when a request is made while the computer that holds the Project isn't connected.
repo-settings-not-connected = 프로젝트가 있는 기기에 연결되어 있지 않아 읽거나 저장하지 못했어요.
# Shown when the settings file changed since it was read.
repo-settings-scripts-changed = 파일을 읽은 뒤 내용이 바뀌어 저장하지 않았어요. 변경 사항을 다시 입력하세요.
# The line under the question before removing a run script. Keep the file name.
repo-settings-remove-script-line = 이 프로젝트의 settings.toml에서 제거돼요. 다시 사용하려면 추가하세요.
# The new script's name field label.
repo-settings-new-name = 이름
# The new script's command field label.
repo-settings-new-command = 명령
# The button that adds the new script.
repo-settings-add = 추가
# The new script's row: label, then the line under it. "dev" is an example script name.
repo-settings-add-script = 실행 스크립트 추가
repo-settings-add-script-hint = dev와 같은 이름과 실행할 명령을 입력하세요.

# Settings file pane: the section about edits made in the checkout.
repo-settings-stranded-section = 체크아웃의 변경 사항
# The checkout's file has edits that are on no branch. Keep the `backticks` and the file name.
repo-settings-stranded = 체크아웃의 `.ensemblr/settings.toml`에 어느 브랜치에도 없는 변경 사항이 있어요. 워크스페이스에 게시하고 해당 브랜치를 병합하면 프로젝트에 반영돼요.
# Nothing is stranded in the checkout. Keep the `backticks` and the file name.
repo-settings-not-stranded = 체크아웃의 `.ensemblr/settings.toml`이 마지막 커밋과 같아 게시할 내용이 없어요.
# The Workspace picker's row here: label, then the line under it.
repo-settings-publish-to = 게시 위치
repo-settings-publish-to-hint = 체크아웃의 변경 사항을 저장할 settings.toml이 있는 워크스페이스예요.
# Button: preview the merge.
repo-settings-preview = 병합 미리보기

# Button: publish the checkout's edits onto a Workspace. $workspace is its name.
repo-settings-publish = { $workspace }에 게시
# What the preview's diff is. $workspace is the Workspace's name. Keep the file name.
repo-settings-preview-heading = { $workspace }의 settings.toml에서 다음 줄이 바뀌어요.
# The merge changes nothing. $workspace is the Workspace's name.
repo-settings-nothing-to-merge = { $workspace }에 이 설정이 이미 있어 병합할 내용이 없어요.
# The merge conflicts. $count is the number of conflicts, $workspace the Workspace's name.
repo-settings-conflicted = 병합 충돌이 { $count }개 있어 두 파일 모두 그대로예요. { $workspace }의 파일을 직접 편집하세요.
# Published, with where the old file is. $workspace is the Workspace's name, $path where its file from before is kept. Keep the `backticks`.
repo-settings-published = { $workspace }에 게시했어요. 이전 파일은 `{ $path }`에 있어요.
# The restore row: label, then the line under it.
repo-settings-restore = 체크아웃의 사본 복원
repo-settings-restore-hint = 변경 사항을 브랜치에 저장한 뒤 체크아웃의 파일을 마지막 커밋 상태로 되돌려요.
# The restore button.
repo-settings-restore-button = 복원
# The question before restoring. Keep the `backticks` and the file name.
repo-settings-restore-question = 체크아웃의 `.ensemblr/settings.toml`을 마지막 커밋 상태로 되돌릴까요? 먼저 편집한 파일의 사본을 저장해요.
# The restore dialog's confirm button.
repo-settings-restore-confirm = 복원
# The restore dialog's cancel button.
repo-settings-cancel = 취소
# Restored, with where the edited copy is. $path is that copy's path. Keep the `backticks`.
repo-settings-restored = 복원했어요. 편집한 체크아웃 사본은 `{ $path }`에 있어요.

# Actions pane: the line over the prompts. Keep the file name.
repo-settings-actions-line = 개인 문구는 내 동작에만 적용돼요. 팀원에게는 settings.toml의 공유 문구가 적용돼요.
# Actions pane: the prompts' section title.
repo-settings-prompts = 동작 프롬프트
# A prompt's label, then the line under it.
repo-settings-prompt-code-review = 코드 검토
repo-settings-prompt-code-review-hint = 검토 버튼의 동작을 지정해요.
repo-settings-prompt-create-pr = 풀 리퀘스트 또는 병합 요청 만들기
repo-settings-prompt-create-pr-hint = 풀 리퀘스트 또는 병합 요청 만들기 동작을 지정해요.
repo-settings-prompt-fix-errors = 오류 해결
repo-settings-prompt-fix-errors-hint = 오류 해결 동작을 지정해요.
repo-settings-prompt-resolve-conflicts = 충돌 해결
repo-settings-prompt-resolve-conflicts-hint = 충돌 해결 동작을 지정해요.
repo-settings-prompt-branch-rename = 브랜치 이름
repo-settings-prompt-branch-rename-hint = 에이전트가 브랜치 이름을 짓는 방식을 지정해요.
repo-settings-prompt-general = 모든 새 채팅
repo-settings-prompt-general-hint = 이 프로젝트의 모든 새 채팅에서 첫 메시지 앞에 추가돼요.
# The committed text's label. Keep the file name.
repo-settings-shared = settings.toml에 공유됨
# The chip of a prompt whose committed text applies. Keep the file name.
repo-settings-from-settings-toml = settings.toml에서 가져옴
# Where the shared text comes from instead, when it isn't committed. $source is a layer's name.
repo-settings-shared-from = 출처: { $source }
# Shown when a prompt has no shared text.
repo-settings-no-shared = 공유 문구가 없어요.

# The user's own text's label.
repo-settings-yours-label = 개인 문구
# The user's own text's empty field.
repo-settings-yours-placeholder = 이 동작에 사용할 개인 문구
# Says that the user's own text wins over the shared text.
repo-settings-yours-wins = 내 경우에만 개인 문구가 공유 문구를 대신해요.

# Security pane: the section title.
repo-settings-permission-mode = 권한 모드
# The line under it.
repo-settings-permission-line = 이 기기에서 프로젝트의 에이전트가 승인 없이 할 수 있는 작업 범위예요. 워크스페이스에 자체 모드가 있으면 우선 적용돼요.
# The choice that follows the lower layers. Keep the file name.
repo-settings-follow-config = config.json 따르기
# The same choice naming the mode it gives now. $mode is a Permission mode's name.
repo-settings-follow-config-mode = config.json 따르기: { $mode }
repo-settings-follow-config-hint = config.json이 이 프로젝트에 지정한 모드예요.
# A Permission mode's name, then the line under it.
repo-settings-mode-workspace-trusted = 워크스페이스 신뢰
repo-settings-mode-workspace-trusted-hint = 워크스페이스 내부에서 자유롭게 작업해요. 외부에서 작업하기 전에 물어요.
repo-settings-mode-approval-required = 승인 필요
repo-settings-mode-approval-required-hint = 쓰기 작업을 할 때마다 먼저 물어요.
repo-settings-mode-read-only = 읽기 전용
repo-settings-mode-read-only-hint = 에이전트가 아무것도 변경하지 않아요.

# Environment pane: the variables in effect.
repo-settings-variables-in-effect = 적용 중
# The line under them.
repo-settings-variables-in-effect-line = 이 프로젝트의 에이전트, 실행 스크립트, 터미널에 전달되는 값과 각 값의 출처예요.
# Shown when the Project has no variables.
repo-settings-no-variables = 이 프로젝트에 설정된 변수가 없어요.
# A variable that is the user's own.
repo-settings-variable-yours = 개인 설정
# A variable's source. $source is a layer's name.
repo-settings-variable-from = 출처: { $source }
# A variable's source when a higher layer hides the user's own. $from is the text of the source above.
repo-settings-variable-shadowed = { $from }에서 가져옴(개인 설정보다 우선)
# The user's own variables, as a section title.
repo-settings-yours = 개인 설정
# The line under them. Keep NAME=value and the file names as they are.
repo-settings-yours-line = 이 기기의 이 프로젝트에 적용할 NAME=value를 한 줄에 하나씩 입력하세요. 변수별로 settings.toml, 개인 설정, config.json 순으로 우선해요.
# A line that isn't NAME=value. $line is its number. Keep NAME=value as it is.
repo-settings-bad-variable = { $line }번째 줄이 NAME=value 형식이 아니거나 이름에 문자, 숫자, _ 외의 문자가 있어 저장하지 않았어요.

# The Git pane's forge row: its label, then the line under it. Say that the host decides when it is left on automatic.
repo-settings-git-forge = 포지

repo-settings-git-forge-hint = 호스트만으로 알 수 없을 때 이 저장소가 있는 포지를 지정해요. 자체 관리형 GitLab은 여기서 GitLab을 고르거나 glab에 로그인해야 해요.

# The forge row's choices: the name, then the line under it. Keep each short.
repo-settings-git-forge-auto = 자동

repo-settings-git-forge-auto-line = 호스트로 판단해요

# Same as English.
repo-settings-git-forge-github = GitHub

repo-settings-git-forge-github-line = gh를 통한 풀 리퀘스트

# Same as English.
repo-settings-git-forge-gitlab = GitLab

repo-settings-git-forge-gitlab-line = glab을 통한 병합 요청

repo-settings-git-forge-none = 없음

repo-settings-git-forge-none-line = 풀 리퀘스트와 병합 요청 없음

# The forge section's title in the Git pane.
repo-settings-forge = 포지
