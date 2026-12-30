## Phase 15's command labels, Settings pane names, theme names, and what a
## settings refusal or notice says.

# Menu and palette label: opens the Settings window.
settings-command-open-settings = 설정…
# Menu and palette label: closes the Settings window.
settings-command-close-settings = 설정 닫기
# Menu and palette label: opens Repository Settings.
settings-command-open-repo-settings = 저장소 설정…
# Menu and palette label: opens the command palette.
settings-command-show-palette = 명령 팔레트…
# Menu and palette label: runs the setup wizard.
settings-command-run-setup-wizard = 설정 마법사…
# Menu and palette label: checks the setup again.
settings-command-recheck-setup = 설정 다시 점검
# Menu and palette label: copies the diagnostics bundle to the clipboard.
settings-command-copy-diagnostics = 진단 정보 번들 복사
# Menu and palette label: opens the file config.json; keep config.json as it is.
settings-command-open-config-file = config.json 열기
# Menu and palette label: opens the Workspace in the user's primary editor.
settings-command-open-in-primary = 편집기에서 열기
# Menu and palette label: opens the Open in menu.
settings-command-open-in-menu = 다른 앱에서 열기…
# Palette label for opening in a specific app.
settings-command-open-in-target = 다른 앱에서 열기
# Menu and palette label: copies the Workspace's path.
settings-command-copy-path = 경로 복사
# Menu and palette label: opens a repository from GitHub, GitLab or any git address as a Project.
settings-command-open-hosted-project = 저장소 열기…
# Menu and palette label: starts a Quick Start Project.
settings-command-quick-start = 빠른 시작…

# View's submenu of Settings panes.
settings-submenu-settings = 설정
# View's submenu of themes.
settings-submenu-appearance = 모양

# A Settings pane's name, in the nav and after "Settings:" in the palette.
settings-pane-about = 정보
settings-pane-general = 일반
settings-pane-models = 모델
settings-pane-harnesses = 하네스
# The panes of environment variables. Not "Environments", so they don't read as the Environments pane of Machines.
settings-pane-variables = 변수
# Same as English.
settings-pane-git = Git
settings-pane-appearance = 모양
settings-pane-integrations = 연동
# The app menu's item that opens the Integrations pane.
settings-pane-integrations-menu = 연동…
# The pane of Machines (Environments).
settings-pane-environments = 환경
settings-pane-diagnostics = 진단
settings-pane-shortcuts = 단축키
settings-pane-experimental = 실험 기능
settings-pane-secrets = 시크릿

# The Repository pane that says which Linear and Kaneo issues belong to the repository.
settings-pane-issues = 이슈
settings-pane-scripts = 스크립트
settings-pane-settings-file = 설정 파일
settings-pane-actions = 동작
settings-pane-security = 보안

# A theme's name. "Match System" follows the operating system's light or dark setting.
settings-theme-system = 시스템 설정 따르기
settings-theme-light = 라이트
settings-theme-dark = 다크

# A refusal, shown in a toast or under the row it is about.
settings-failure-locked = 관리되는 설정이라 여기서 바꿀 수 없어요.
settings-failure-invalid = 이 설정에 사용할 수 없는 값이라 기존 값을 유지했어요.
settings-failure-not-writable = 에이전트는 이 설정을 바꿀 수 없어요. 설정에서 직접 바꿀 수 있어요.
settings-failure-config-changed = Ensemblr가 저장하는 중에 config.json이 계속 바뀌어 저장하지 못했어요. 다시 시도하세요.
# $variable is the name of an environment variable.
settings-failure-root-from-environment = { $variable }에서 루트 폴더를 지정하므로 여기서 바꿀 수 없어요.
settings-failure-unknown-open-target = 앱이 더 이상 없어요. 목록을 새로고침하고 다른 앱을 선택하세요.
settings-failure-launch-failed = 앱을 시작하지 못했어요.
# $status is the exit status number.
settings-failure-launch-exited = 앱이 시작하지 못하고 종료됐어요(상태 코드 { $status }).
settings-failure-preview-stale = 미리보기 후 설정이 바뀌었어요. 병합 결과를 다시 미리 보세요.
# $count is the number of conflicts.
settings-failure-merge-conflicted = 병합 충돌이 { $count }개 있어 두 파일 모두 그대로예요. 충돌을 직접 해결하세요.
settings-failure-root-settings-staged = 프로젝트의 settings.toml에 스테이징된 변경 사항이나 충돌이 있어 복원하지 않았어요.
# $forge is github, gitlab or other: the forge of the owner the repository was created under.
settings-failure-publish-failed = { $forge ->
    [github] GitHub에서 저장소를 만들지 못해 생성된 항목이 없어요.
    [gitlab] GitLab에서 저장소를 만들지 못해 생성된 항목이 없어요.
   *[other] 호스팅 서비스에서 저장소를 만들지 못해 생성된 항목이 없어요.
}

# Why a file wasn't written. $path is the file's path.
settings-write-permission-denied = Ensemblr에 { $path } 경로에 쓸 권한이 없어요.
settings-write-no-space = 디스크가 가득 차서 { $path } 경로에 쓰지 못했어요.
settings-write-read-only = { $path } 경로가 읽기 전용 디스크에 있어요.
settings-write-other = Ensemblr가 { $path } 경로에 쓰지 못했어요. 로그에서 원인을 확인하세요.

# Why a folder can't be the root.
settings-root-relative = 폴더의 전체 경로를 입력하세요.
settings-root-not-a-directory = 선택한 경로는 파일이에요. 폴더를 선택하세요.
settings-root-not-writable = Ensemblr가 해당 폴더에 쓸 수 없어요.
# $entries is the number of other items in the folder.
settings-root-unmanaged-content = 폴더에 다른 항목이 이미 { $entries }개 있어요. 빈 폴더나 Ensemblr에서 이전에 사용한 폴더를 선택하세요.
settings-root-forbidden = Concierge 같은 다른 앱에서 사용하는 폴더예요. 다른 폴더를 선택하세요.

# A notice: why a new Project wasn't published to GitHub.
settings-notice-publish-gh-missing = gh가 설치되지 않아 지금은 프로젝트가 이 기기에만 있어요.
settings-notice-publish-gh-signed-out = gh에 로그인하지 않아 지금은 프로젝트가 이 기기에만 있어요.
settings-notice-publish-owner-refused = 해당 소유자에 새 저장소를 추가할 수 없어 지금은 프로젝트가 이 기기에만 있어요.
# $forge is github, gitlab or other: the forge of the owner the repository was created under.
settings-notice-publish-failed = { $forge ->
    [github] GitHub에서 저장소 생성을 거부해 지금은 프로젝트가 이 기기에만 있어요.
    [gitlab] 지금은 프로젝트가 이 기기에만 있어요. GitLab에 게시를 끝내지 못했어요. 저장소가 이미 있을 수 있으니 다시 시도하기 전에 확인해 주세요.
   *[other] 호스팅 서비스에서 저장소 생성을 거부해 지금은 프로젝트가 이 기기에만 있어요.
}
# A notice after the root moved. $count is the number of repositories in the new root's repos folder that aren't Projects yet.
settings-notice-unregistered-clones = 새 루트의 repos 폴더에 아직 프로젝트가 아닌 저장소가 { $count }개 있어요. '프로젝트 열기…'로 추가하세요.
# Open repository's title.
settings-open-title = 저장소 열기
# The label above its address field.
settings-open-address = 저장소 주소
# Its address field's placeholder. Say that owner/name, a group path, a host path or any git URL all work.
settings-open-filter = 저장소를 검색하거나 주소 붙여넣기
# The label above its list, which holds the repositories of every forge the user is signed in to.
settings-open-recent = 내 저장소
# What the list says while the forges answer.
settings-open-loading = 저장소를 불러오는 중…
# What the list says when nothing matches the address.
settings-open-no-results = 일치하는 저장소가 없어요. 주소를 붙여넣으면 복제할 수 있어요.

# A notice: why a new Project wasn't published to GitLab.
settings-notice-publish-glab-missing = glab이 설치되지 않아 프로젝트는 당분간 이 컴퓨터에만 있어요.

settings-notice-publish-glab-signed-out = glab에 로그인하지 않아 프로젝트는 당분간 이 컴퓨터에만 있어요.

# The pill of a project only the host's signed-in users see. Keep it short.
settings-gitlab-internal = 내부
# What the list says when the user isn't signed in to any forge. Calm, never an error: gh and glab are the tools.
settings-open-signed-out = gh 또는 glab으로 로그인하면 저장소 목록을 볼 수 있어요. 주소를 붙여넣어 복제할 수도 있어요.
# Quick start: the label above the owner select, which lists the owners of every forge the user is signed in to.
settings-quick-start-owner = 소유자

# Same as English.
settings-forge-mark = { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] Git
} · { $host }
# The owner select while a forge is asked for its owners. $forge is `github` or `gitlab`.
settings-quick-start-loading = { $forge ->
    [gitlab] GitLab에서 그룹을 가져오는 중…
   *[github] GitHub에서 계정을 가져오는 중…
}
# The owner select's only choice when no forge is signed in.
settings-quick-start-this-computer = 이 컴퓨터에만
# Quick start's note under it. Neither forge is signed in; `gh` and `glab` are the commands.
settings-quick-start-local-only = gh 또는 glab으로 로그인하면 빠른 시작에서 프로젝트도 게시할 수 있어요.

# A GitLab namespace the user owns, among the owners. $path is the namespace.
settings-quick-start-gitlab-you = { $path }(나)
settings-command-open-repo-automations = 저장소 자동화…

# A Settings page: what agents remember.
settings-pane-memory = 메모리
