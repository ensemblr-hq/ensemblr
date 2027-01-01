
## Settings: the model and state layers (defaults, storage, network, about, shortcuts, skills, open at login, keys)

# Defaults for new Tasks, line at the top of the pane. `concierge chat` is a command; keep it in backticks.
settings-m-defaults-applies-to = 기본 창, 빠른 패널 및 `concierge chat`에서 시작한 새 작업에 적용돼요. 자동화에는 자체 설정이 적용돼요.

# Defaults for new Tasks, note under the "Follow my last choice" switch.
settings-m-defaults-follow-note = 작업의 접근 수준이나 승인 모드를 바꾸면 새 작업도 해당 설정으로 시작해요.

# Note after a change switched Grants off. { $name } is a Grant such as Browser control, { $level } the Access level.
settings-m-defaults-off-one = { $level } 수준에서는 허용되지 않아 { $name } 권한이 꺼졌어요.

# Same for several Grants. { $names } is a list of Grants.
settings-m-defaults-off-many = { $level } 수준에서는 허용되지 않아 { $names } 권한이 꺼졌어요.

# Confirm dialog title before every new Task starts at Full access.
settings-m-defaults-full-title = 모든 새 작업을 전체 접근으로 시작할까요?

# Confirm dialog text for Full access.
settings-m-defaults-full-detail = 새 작업이 격리 없이 사용자 권한으로 실행돼요.

# Confirm button for Full access.
settings-m-defaults-full-confirm = 전체 접근 사용

# Confirm dialog title before every new Task starts in Never ask mode.
settings-m-defaults-never-ask-title = 모든 새 작업을 묻지 않음으로 시작할까요?

# Confirm dialog title before every new Task starts in Auto mode.
settings-m-defaults-auto-title = 모든 새 작업을 자동 모드로 시작할까요?

# Confirm dialog text for Auto mode.
settings-m-defaults-auto-detail = 새 작업은 접근 수준 안에서 확인 없이 실행돼요.

# Confirm button for Auto mode.
settings-m-defaults-auto-confirm = 자동 사용

# Confirm dialog title before a Grant is on for every new Task. { $grant } is the Grant's name.
settings-m-defaults-grant-title = 모든 새 작업에 { $grant } 권한을 켤까요?

# Confirm dialog text for the browser control Grant.
settings-m-defaults-grant-detail-browser = 새 작업이 로그인된 실제 브라우저를 사용할 수 있어요.

# Confirm dialog text for the computer use Grant.
settings-m-defaults-grant-detail-computer = 응답 차례마다 허용하면 새 작업에서 화면을 보고 마우스와 키보드를 조작할 수 있어요.

# Confirm button for a Grant. { $grant } is the Grant's name.
settings-m-defaults-grant-confirm = { $grant } 켜기

# Access level row note. { $note } is what the level allows, { $names } the Grants it switches off.
settings-m-defaults-level-switches-off = { $note } { $names } 권한이 꺼져요.

# Approval mode row note for Ask.
settings-m-defaults-mode-ask = 파일 쓰기, 셸 명령 실행, 외부로 보내는 작업마다 먼저 물어요.

# Approval mode row note for Auto.
settings-m-defaults-mode-auto = 자동으로 진행해요. 작업 전용 공간 밖의 파일을 영구 삭제할 때는 먼저 물어요.

# Approval mode row note for Never ask. Ask first is a Connector setting.
settings-m-defaults-mode-never-ask = 먼저 묻기로 설정한 커넥터를 사용할 때만 물어요.

# Model and thinking level lists, first row: Claude Code's own default.
settings-m-defaults-claude-code-default = Claude Code 기본값

# Model list, shown while Claude Code has not said which models it offers.
settings-m-defaults-models-unknown = Claude가 시작되면 모델이 표시돼요.

# Model list, line under the first row when Claude Code gives no description.
settings-m-defaults-whichever-model = Claude Code가 선택한 모델을 사용해요.

# Model list, line under the first row when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-in-use-until = Claude Code에서 { $name } 모델을 다시 제공할 때까지 사용해요.

# Model list, warning when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-no-longer-offered = Claude Code에서 { $name } 모델을 더 이상 제공하지 않아요. 새 작업은 Claude Code의 기본 모델로 시작해요.

# Model name with the 1M token context suffix. { $name } is the model alias, such as Sonnet.
settings-m-defaults-wide-context = { $name } (컨텍스트 100만 토큰)

# Thinking level row, line under Claude Code default.
settings-m-defaults-think-default-detail = Claude Code가 답변 전에 얼마나 오래 생각할지 정해요.

# Thinking level row name.
settings-m-defaults-think-low = 낮음

# Thinking level row, line under Low.
settings-m-defaults-think-low-detail = 가장 빠름

# Thinking level row name.
settings-m-defaults-think-medium = 중간

# Thinking level row, line under Medium.
settings-m-defaults-think-medium-detail = 속도와 깊이의 균형

# Thinking level row name.
settings-m-defaults-think-high = 높음

# Thinking level row, line under High.
settings-m-defaults-think-high-detail = 더 깊게 생각

# Thinking level row name.
settings-m-defaults-think-xhigh = 매우 높음

# Thinking level row, line under Extra high.
settings-m-defaults-think-xhigh-detail = 한층 더 깊게 생각

# Thinking level row name.
settings-m-defaults-think-max = 최대

# Thinking level row, line under Max.
settings-m-defaults-think-max-detail = 가장 깊게 생각

# Storage settings, line at the top of the pane.
settings-m-storage-intro = 삭제된 작업을 포함해 Concierge와 작업이 이 컴퓨터에 보관하는 데이터를 확인할 수 있어요. 여기서 제거한 파일은 휴지통으로 이동해요.

# Storage settings, line under the "Clean up deleted Tasks" button: what it takes and what it leaves.
settings-m-storage-cleanup-line = 작업 전용 공간과 에이전트의 세션 파일을 정리해요. 작업에서 첨부 폴더나 홈 폴더에 만든 파일은 남아요. 작업 목록에서 하나씩 제거할 수 있어요.

# Storage settings, line above the list of Tasks.
settings-m-storage-tasks-line = 삭제하지 않은 모든 작업과 디스크에 파일이 남아 있는 삭제된 작업을 보관 데이터와 함께 표시해요. 여러 작업을 선택해 한꺼번에 삭제할 수 있어요.

# Storage settings, line above the orphans: files that belong to no Task.
settings-m-storage-orphans-line = Concierge가 알고 있는 작업에 속하지 않는 작업 전용 공간의 폴더와 Claude Code 파일이에요.

# Storage settings, note under the speech model row: what removing it costs.
settings-m-storage-speech-model-note = 다음에 받아쓰기를 사용하면 필요한 모델을 다시 다운로드해요.

# Storage settings, tooltip on a disabled Move to trash button for a live Task's Scratch or Claude Code files.
settings-m-storage-in-use = 작업에서 아직 사용 중이에요. 제거하려면 작업을 삭제하세요.

# Storage settings, tooltip on a disabled Move to trash button for an Output outside the cleanable folders.
settings-m-storage-outside = Concierge에서 정리할 수 있는 폴더의 범위 밖에 있어요.

# Storage settings, title for a Task that has no title yet.
settings-m-storage-untitled = 제목 없음

# Storage settings, filter choice: all Tasks, live and deleted.
settings-m-storage-shown-all = 전체

# Storage settings, filter choice: only Tasks that were not deleted.
settings-m-storage-shown-live = 활성

# Storage settings, filter choice: only deleted Tasks.
settings-m-storage-shown-deleted = 삭제됨

# Storage settings, sort choice: largest first.
settings-m-storage-sort-size = 크기

# Storage settings, sort choice: latest first.
settings-m-storage-sort-date = 날짜

# Storage settings, Project filter choice for a Project without a name.
settings-m-storage-unnamed-project = 이름 없는 프로젝트

# Storage settings, Project filter choice for Tasks in no Project.
settings-m-storage-no-project = 프로젝트 없음

# Storage settings, Project filter button when no Project is picked.
settings-m-storage-all-projects = 모든 프로젝트

# Dialog title before a deleted Task is removed from the Sync server. { $title } is the Task's title.
settings-m-storage-remove-title = 서버에서 '{ $title }' 작업을 제거할까요?

# Dialog text under that title. { $server } is the Sync server's host.
settings-m-storage-remove-note = { $server } 서버에서 기록, 파일, 게시된 사본이 영구 삭제돼요. 내 기기와 공유받은 사람의 기기를 포함해 이 작업을 보관하는 모든 기기에서 다음 동기화 때 해당 사본을 삭제해요. 아직 동기화하지 않은 기기에는 그때까지 사본이 남아요. 되돌릴 수 없어요.

# Task title used inside the remove-from-server question when the Task has no title.
settings-m-storage-untitled-task = 제목 없는 작업

# Line under a Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-active = 최근 활동 { $when }

# Line under a deleted Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-deleted = { $when } 삭제됨

# Storage totals bar legend: Task Scratch folders.
settings-m-storage-share-scratch = 작업 전용 공간

# Storage totals bar legend: files attached to messages.
settings-m-storage-share-attachments = 첨부 파일

# Storage totals bar legend: Outputs kept outside a Scratch folder.
settings-m-storage-share-outputs-elsewhere = 작업 전용 공간 밖의 결과 파일

# Storage totals bar legend: Claude Code session files.
settings-m-storage-share-claude-sessions = Claude Code 세션

# Storage totals bar legend: Codex session files.
settings-m-storage-share-codex-sessions = Codex 세션

# Storage totals bar legend: Pi session files.
settings-m-storage-share-pi-sessions = Pi 세션

# Storage totals bar legend: Muse Code session files.
settings-m-storage-share-muse-sessions = Muse Code 세션

# Storage totals bar legend: downloaded speech models.
settings-m-storage-share-speech-models = 음성 모델

# Storage totals bar legend: Concierge's database.
settings-m-storage-share-database = 데이터베이스

# Storage item kind label: a Scratch folder.
settings-m-storage-kind-scratch = 작업 전용 공간

# Storage item kind label: an Output the Task created.
settings-m-storage-kind-created = 생성됨

# Storage item kind label: an Output the Task changed.
settings-m-storage-kind-changed = 변경됨

# Storage item kind label: a folder the Task works in.
settings-m-storage-kind-work-folder = 작업용 폴더

# Storage item kind label: the downloaded speech model.
settings-m-storage-kind-speech-model = 음성 모델

# Storage item line when the file is gone.
settings-m-storage-missing = 없음

# Storage item line. { $size } is a size such as 2.1 MB.
settings-m-storage-in-attachments = 첨부 파일 { $size }

# Storage item line for an Output or work folder inside the Task's Scratch.
settings-m-storage-in-scratch = 이 작업의 작업 전용 공간에 있음

# Summary of files a bulk action moves to the trash, such as "3 items, 2.1 MB".
settings-m-storage-batch-summary = 항목 { $count }개, { $size }

# Count of files, such as "3 items".
settings-m-storage-items = 항목 { $count }개

# Message after files were moved to the trash. { $size } is the space freed.
settings-m-storage-trashed = 항목 { $count }개 ({ $size })를 휴지통으로 옮겼어요.

# Storage settings, tooltip on a deleted Task that can't be picked for bulk cleanup.
settings-m-storage-nothing-to-clean = 첨부 폴더나 홈 폴더에 있는 파일만 남았어요. 하나씩 제거하세요.

settings-m-storage-hidden-tasks = 디스크에 남은 파일이 없는 삭제된 작업 { $count }개는 숨겨져 있습니다.

# Storage settings, bulk summary under the list. "Tasks" are Concierge Tasks.
settings-m-storage-bulk-summary = 작업 { $count }개, { $size }

# Dialog title before deleting one picked Task. { $title } is the Task's title.
settings-m-storage-bulk-delete-one = '{ $title }' 작업을 삭제할까요?

# Dialog title before deleting several picked Tasks.
settings-m-storage-bulk-delete-many = 작업 { $count }개를 삭제할까요?

# Dialog text when the one picked Task was deleted already. { $size } is the space its files take.
settings-m-storage-bulk-description-already-one = 이미 삭제한 작업이에요. 작업 전용 공간과 세션 파일 ({ $size })을 휴지통으로 옮겨요. 작업에서 첨부 폴더나 홈 폴더에 만든 파일은 남아요.

# Dialog text when every picked Task was deleted already.
settings-m-storage-bulk-description-already-many = 이미 삭제한 작업이에요. 작업 전용 공간과 세션 파일 ({ $size })을 휴지통으로 옮겨요. 작업에서 첨부 폴더나 홈 폴더에 만든 파일은 남아요.

# Dialog text when the one picked Task is live.
settings-m-storage-bulk-description-live-one = 대화가 삭제되고 작업 전용 공간과 세션 파일 ({ $size })은 휴지통으로 이동해요. 작업에서 첨부 폴더나 홈 폴더에 만든 파일은 남아요.

# Dialog text when several live Tasks are picked.
settings-m-storage-bulk-description-live-many = 대화가 삭제되고 작업 전용 공간과 세션 파일 ({ $size })은 휴지통으로 이동해요. 작업에서 첨부 폴더나 홈 폴더에 만든 파일은 남아요.

# Dialog text when live Tasks are picked together with exactly one that was deleted already.
settings-m-storage-bulk-description-mixed-one = 대화가 삭제되고 작업 전용 공간과 세션 파일 ({ $size })은 휴지통으로 이동해요. 이 중 이미 삭제된 작업 1개에는 파일만 남아 있어요. 작업에서 첨부 폴더나 홈 폴더에 만든 파일은 남아요.

# Dialog text when live Tasks are picked together with { $already } that were deleted already (two or more).
settings-m-storage-bulk-description-mixed-many = 대화가 삭제되고 작업 전용 공간과 세션 파일 ({ $size })은 휴지통으로 이동해요. 이 중 이미 삭제된 작업 { $already }개에는 파일만 남아 있어요. 작업에서 첨부 폴더나 홈 폴더에 만든 파일은 남아요.

# Storage settings, row over the list while nothing is picked.
settings-m-storage-select-all = 모두 선택

# Storage settings, row over the list. { $picked } of { $selectable } Tasks are picked and take { $size }.
settings-m-storage-selection-line = { $selectable }개 중 { $picked }개 선택 · { $size }

# Message after Tasks were deleted from the Storage list.
settings-m-storage-bulk-deleted = 작업 { $count }개를 삭제했어요.

# Error when the one live Task could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-one = 작업을 삭제하지 못했어요. ({ $error })

# Error when some of several live Tasks could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-many = 작업 { $asked }개 중 { $failed }개를 삭제하지 못했어요. ({ $error })

# Delete Task dialog text when the Task's storage was not read yet.
settings-m-storage-deletion-general = 대화가 삭제되고 작업 전용 공간과 세션 파일은 휴지통으로 이동해요. 작업에서 첨부 폴더의 파일을 변경했다면 그 파일은 남아요.

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-scratch = 작업 전용 공간 ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-claude = Claude Code 세션 ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-codex = Codex 세션 ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-pi = Pi 세션 ({ $size })

# Part of the delete question: the Muse Code session. { $size } is its size, such as 48 KB.
settings-m-storage-deletion-muse = Muse Code 세션 ({ $size })

# Delete Task dialog text when no files go to the trash.
settings-m-storage-deletion-nothing = 대화가 삭제돼요.

# Delete Task dialog text when one thing goes to the trash. { $what } is such as "its Scratch (2.1 MB)".
settings-m-storage-deletion-one = 대화가 삭제되고 { $what } 항목은 휴지통으로 이동해요.

# Delete Task dialog text when two things go to the trash.
settings-m-storage-deletion-two = 대화가 삭제되고 { $first } 및 { $second } 항목은 휴지통으로 이동해요.

# Delete Task dialog, added after the text above when the Task created Outputs outside its Scratch.
settings-m-storage-deletion-with-outputs = { $moved } 이 작업에서 아래 파일도 만들었어요. 선택한 파일만 함께 삭제돼요.

# Network settings, line at the top of the pane: what the lists are for and when a change takes hold.
settings-m-network-applies-to = 홈 폴더 접근보다 낮은 수준의 모든 작업과 실행에 적용돼요. 에이전트가 다음에 시작할 때 반영돼요. 실행 중인 에이전트는 시작할 때 설정된 호스트를 계속 사용해요.

# Network settings note on what no list can do. `:28981` is a port.
settings-m-network-ports-note = 홈 폴더 접근보다 낮은 수준의 작업은 포트 80과 443에만 접근할 수 있어요. `:28981`에서 실행되는 Paperless처럼 다른 포트를 사용하려면 홈 폴더 접근을 선택하세요.

# Network settings note on why a host on this computer can stay blocked after it was added.
settings-m-network-localhost-note = 이 컴퓨터만 가리키는 이름은 `localhost` 또는 해당 주소도 목록에 추가할 때까지 차단돼요.

# Network settings line above the user's own hosts. Folder access and Sandboxed are access levels.
settings-m-network-your-hosts-line = 폴더 접근에서는 이 호스트에 접근할 수 있어요. 샌드박스에서는 하네스에 필요한 호스트에만 접근할 수 있어요.

# Network settings line above a Connector's hosts. Home access, Sandboxed are access levels.
settings-m-network-servers-line = 샌드박스를 포함해 홈 폴더 접근보다 낮은 모든 수준에서 각 커넥터는 자체 호스트에 접근할 수 있어요.

# Network settings line above the built-in hosts.
settings-m-network-built-in-line = 모든 작업에서 기본으로 사용할 수 있어요.

# Network settings line above the hosts a Task's proxy refused.
settings-m-network-refused-line = 호스트를 추가하면 폴더 접근 수준에서 접근할 수 있어요. 아래는 이전에 작업에서 접근하려다 차단된 호스트예요.

# Alert note when the network settings file is invalid; what is wrong with the file shows under it.
settings-m-network-problem-note = 네트워크 설정 파일의 오류를 고칠 때까지 전체 접근보다 낮은 수준의 작업을 시작할 수 없어요. 파일을 열고 아래 문제를 고친 후 다시 시도하세요.

# Placeholder of the host field while it is empty.
# Same as English.
settings-m-network-placeholder = example.com

# Refusal under the host field when the host is already listed. { $host } is the typed host.
settings-m-network-already-in-list = `{ $host }` 호스트가 이미 이 목록에 있어요.

# Refusal under the host field when a listed pattern covers the typed host.
settings-m-network-list-covers = 목록의 `{ $listed }` 항목에 `{ $host }` 호스트가 이미 포함돼요.

settings-m-network-invalid = `{ $host }`은(는) 호스트 이름, `*.` 와일드카드, IP 주소가 아닙니다.
settings-m-network-apex = 이 항목은 { $apex }의 하위 도메인만 포함하고 { $apex } 자체는 포함하지 않습니다. 필요하면 { $apex }도 따로 추가하세요.
settings-m-network-shared-service = { $service }은(는) 누구의 사이트든 호스팅하므로 *.{ $service }을(를) 쓰면 작업이 낯선 사람의 것까지 모두 접속할 수 있습니다. 정확한 호스트를 지정하세요.
settings-m-network-top-level = *.{ $domain }은(는) .{ $domain } 아래의 모든 사이트를 포함합니다. 필요한 호스트를 지정하세요.

# Refusal under the host field when a built-in host is reached at every access level.
settings-m-network-reached-every-level = 모든 수준에서 이미 `{ $host }` 호스트에 접근할 수 있어요.

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-every-level-through = 모든 수준에서 이미 `{ $through }` 항목을 통해 `{ $host }` 호스트에 접근할 수 있어요.

# Refusal under the host field when a built-in host is reached by Folder access.
settings-m-network-reached-folder-access = 폴더 접근에서는 이미 `{ $host }` 호스트에 접근할 수 있어요.

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-folder-access-through = 폴더 접근에서는 이미 `{ $through }` 항목을 통해 `{ $host }` 호스트에 접근할 수 있어요.

# About, and the copied version info: the build of a development build.
settings-m-about-development-build = 개발 빌드

# About, "Installed" row: the app was built from source, not installed as an AppImage or from Nix.
settings-m-about-install-mac-app = Mac 앱
settings-m-about-install-source = 소스에서 빌드

# Copied version info line. { $build } is a commit and date, or the development build text.
settings-m-about-build-line = 빌드 · { $build }

# Copied version info line. { $install } is AppImage, Nix or the built-from-source text.
settings-m-about-installed-line = 설치 방식 · { $install }

# Copied version info line. { $id } is the app id, such as dev.ensemblr.concierge.
settings-m-about-app-id-line = 앱 ID · { $id }

# Copied version info line. { $version } is the daemon's version.
settings-m-about-service-line = 백그라운드 서비스 · { $version }

# Row label in the report's App section.
settings-m-about-row-version = 버전

# Row label in the report's App section.
settings-m-about-row-build = 빌드

# Row label in the report's App section.
settings-m-about-row-installed = 설치 방식

# Row label in the report's App section.
settings-m-about-row-app-id = 앱 ID

# Shortcuts settings, command name: start a new chat.
settings-m-shortcuts-label-new-chat = 새 채팅

# Shortcuts settings, command name: open Settings.
settings-m-shortcuts-label-open-settings = 설정 열기

# Shortcuts settings, command name: search across all Tasks.
settings-m-shortcuts-label-search-tasks = 모든 작업 검색

# Shortcuts settings, command name: go to the previous Task in the sidebar.
settings-m-shortcuts-label-previous-task = 이전 작업

# Shortcuts settings, command name: go to the next Task in the sidebar.
settings-m-shortcuts-label-next-task = 다음 작업

# Shortcuts settings, command name: scroll to the message the user wrote before.
settings-m-shortcuts-label-previous-prompt = 이전 프롬프트

# Shortcuts settings, command name: scroll to the message the user wrote after.
settings-m-shortcuts-label-next-prompt = 다음 프롬프트

# Shortcuts settings, command name: toggle the sidebar.
settings-m-shortcuts-label-toggle-sidebar = 사이드바 표시 전환

# Shortcuts settings, command name: toggle the Outputs panel.
settings-m-shortcuts-label-toggle-outputs = 결과 파일 표시 전환

# Shortcuts settings, command name on macOS: the app stays in the menu bar, so this closes windows only.
settings-m-shortcuts-label-close-all-windows = 모든 창 닫기

# Shortcuts settings, command name on Linux: quit the app.
settings-m-shortcuts-label-quit = 종료

# Shortcuts settings, line under the search command.
settings-m-shortcuts-description-search-tasks = 사이드바의 검색 상자로 커서를 옮겨요.

# Shortcuts settings, line under the previous and next prompt commands.
settings-m-shortcuts-description-prompt-jump = 열린 작업에서 내가 쓴 이전 또는 다음 메시지로 스크롤해요.

# Shortcuts settings, line under the close-all-windows command on macOS.
settings-m-shortcuts-description-quit-mac = Concierge는 메뉴 막대에서 계속 실행돼요. 종료하려면 메뉴 막대 아이콘의 메뉴를 사용하세요.

# Shortcuts settings, line under the quit command on Linux.
settings-m-shortcuts-description-quit = Concierge의 모든 창에서 사용할 수 있어요.

# Shortcuts settings, warning under a command whose keystroke another command has. { $command } is that command's name.
settings-m-shortcuts-clash-command = { $command } 명령에도 쓰이는 단축키

# Shortcuts settings, warning under a command whose keystroke text fields act on.
settings-m-shortcuts-clash-text-fields = 텍스트 입력란에서 사용하는 키

# Send key setting, detail under the Enter option on Linux.
settings-m-shortcuts-detail-enter-linux = Shift+Enter로 줄을 바꿔요.

# Send key setting, detail under the Enter option on macOS. ⇧ is the Shift key glyph.
settings-m-shortcuts-detail-enter-mac = ⇧Enter로 줄을 바꿔요.

# Send key setting, detail under the Ctrl+Enter (⌘Enter on macOS) option.
settings-m-shortcuts-detail-ctrl-enter = Enter로 줄을 바꿔요.

# Composer hint. { $keys } is the key that sends, such as Enter or Ctrl+Enter.
settings-m-shortcuts-hint-send = { $keys }로 보내기

# Quick panel hint under an answer. { $keys } is the key that sends.
settings-m-shortcuts-hint-quick-panel = { $keys }로 질문 · Esc로 닫기

# Skills section, text under the section title. Scratch is a Task's own folder.
settings-m-skills-intro = 스킬은 작업에 맞을 때 모든 에이전트가 불러오는 지침이에요. 다른 기기와도 동기화돼요. 전체 접근보다 낮은 수준에서 만든 스킬은 작업 전용 공간에 저장되며 직접 추가할 수 있어요.

# Skills section, line under the Concierge Skills title.
settings-m-skills-concierge-line = 새 작업에서는 에이전트 자체 스킬과 함께 켜둔 Concierge 스킬을 사용해요.

# Skills section, shown when the list of Concierge Skills is empty.
settings-m-skills-none-yet = 아직 Concierge 스킬이 없어요. 추가하면 모든 에이전트에서 사용할 수 있어요.

# Skills section, line under the agents' own skills title.
settings-m-skills-harnesses-line = 에이전트가 직접 관리하는 스킬이에요. Concierge에서는 목록만 볼 수 있으며 추가하거나 제거하려면 해당 에이전트에서 변경하세요.

# Skills section, shown when an agent's list holds none.
settings-m-skills-no-own = 아직 자체 스킬이 없어요.

# Delete dialog title. { $name } is the Skill's name.
settings-m-skills-delete-title = '{ $name }' 스킬을 삭제할까요?

# Delete dialog text under the title.
settings-m-skills-delete-note = 계정의 모든 기기에서 새 작업에 이 스킬이 제공되지 않아요. 되돌릴 수 없어요.

# Count of an agent's own skills, next to its name.
settings-m-skills-counted = { $count ->
    [0] 스킬 없음
   *[other] 스킬 { $count }개
}

# Where an agent keeps its skills, one folder. { $directory } is a path in backticks, drawn as code.
settings-m-skills-looks-in-one = { $directory } 디렉터리에서 찾아요.

# Where an agent keeps its skills, several folders. { $first } is a comma-separated list of paths in backticks, { $last } the final one.
settings-m-skills-looks-in-many = { $first } 및 { $last } 디렉터리에서 찾아요.

# Skill editor title for a new Skill.
settings-m-skills-new-title = 새 스킬

# Skill editor title for an existing Skill. { $name } is the Skill's name.
settings-m-skills-edit-title = { $name } 편집

# Where on macOS the user turns Concierge back on after turning it off. Match the wording of the system's own Settings app.
settings-m-open-at-login-login-items = 시스템 설정 › 일반 › 로그인 항목 및 확장 프로그램

# Open at login row where a Nix configuration decides.
settings-m-open-at-login-managed-by-nix = Nix 구성에서 관리해요.

# Open at login row when the user turned the Mac app off in System Settings. { $where } is the System Settings path.
settings-m-open-at-login-system-settings = { $where }에서 Concierge가 꺼져 있어요. 해당 위치에서 다시 켜세요.

# Open at login row on Linux where home-manager decides. { $option } is a home-manager option name.
settings-m-open-at-login-nix-linux = `{ $option }` 옵션으로 변경하세요.

# Open at login row on macOS where a Nix configuration decides.
settings-m-open-at-login-nix-mac = Nix 구성에서 Concierge 시작을 설정한 곳에서 변경하세요.

# Open at login row when the AppImage leaves the autostart entry to another installation.
settings-m-open-at-login-other-installation = 이 기기에는 home-manager 등 다른 방식으로 설치한 Concierge도 있어요. AppImage는 해당 설치에 영향을 주지 않아요. 해당 설치를 구성한 곳에서 변경하세요.

# Open at login row on Linux for a build that is neither the AppImage nor started by Nix.
settings-m-open-at-login-nothing-linux = 로그인 시 열기는 AppImage 또는 Nix로 설치한 Concierge에서 지원해요. 현재 빌드에서는 사용할 수 없어요.

# Open at login row on macOS for a binary run outside its app bundle.
settings-m-open-at-login-nothing-mac = 로그인 시 열기는 응용 프로그램 폴더의 Concierge.app에서만 지원해요. 현재 빌드는 앱 번들 밖에서 실행 중이에요.

# Recovery key field, while it is empty. Shows the shape of the key; keep the groups of four.
# Same as English.
settings-m-keys-placeholder = XXXX-XXXX-XXXX-…

# Recovery key row while signing in to an Account that exists already.
settings-m-keys-sign-in-key-line = 이 키로 계정의 모든 데이터를 암호화해요. 키가 없으면 이 기기에서 로그인할 수 있지만 데이터가 동기화되지 않아요.

# Row that unlocks an Account. The key is 32 letters and digits.
settings-m-keys-unlock-line = 기록해 둔 영문자와 숫자 32자예요.

# Fingerprint row in Settings. Collaborators are the people a Task is shared with.
settings-m-keys-fingerprint-line = 공동 작업자에게 표시되는 내 키 지문이에요. 상대방에게 표시된 지문이 다르면 일치할 때까지 아무것도 공유하지 마세요.

# Recovery key row of an Account that can make a new key.
settings-m-keys-recovery-row-line = 새 기기에서 이 계정을 열 때 사용해요.

# Dialog title before a new Recovery key replaces the old one.
settings-m-keys-new-key-title = 새 복구 키를 만들까요?

# Dialog note under the new-key question.
settings-m-keys-new-key-note = 현재 복구 키는 더 이상 사용할 수 없어요. 새 기기는 새 키로만 계정 데이터를 읽을 수 있어요. 이미 로그인한 기기는 계속 동기화돼요.

# Title of the screen that shows a Recovery key made with the Account.
settings-m-keys-save-title = 복구 키 보관

# Title of the screen that shows a Recovery key that replaced another.
settings-m-keys-save-new-title = 새 복구 키 보관

# Line on the Recovery key screen saying what the key is for.
settings-m-keys-save-line = 새 기기에서 계정 데이터를 읽으려면 이 키가 필요해요. 비밀번호 관리자에 저장하거나 적어 두세요. 이 키는 지금 한 번만 표시돼요.

# Line on the Recovery key screen saying the old key no longer works.
settings-m-keys-old-key-gone = 이전 복구 키는 더 이상 사용할 수 없어요.

# Warning on the Recovery key screen about losing the key.
settings-m-keys-loss-warning = 이 키와 계정에 로그인된 모든 기기를 잃으면 데이터가 영구적으로 사라져요. 서버 운영자를 포함해 누구도 복구할 수 없어요.

# Checkbox label that has to be ticked before the Recovery key screen closes.
settings-m-keys-kept-label = 안전한 곳에 저장했어요

# Line above the fingerprints in a shared Task's Collaborator list.
settings-m-keys-compare-line = Concierge 밖에서 상대방과 키 지문을 대조하세요. 일치하지 않으면 키가 바뀌었을 수 있어요. 일치할 때까지 아무것도 공유하지 마세요.

# Warning under a Collaborator whose key changed after they were invited.
settings-m-keys-changed-since-invited = 초대 이후 상대방의 키가 바뀌었어요. 더 공유하기 전에 상대방과 이 지문을 확인하세요.

# Warning under the Task's starter whose key changed after the Collaborator joined.
settings-m-keys-changed-since-joined = 작업에 참여한 이후 상대방의 키가 바뀌었어요. 더 공유하기 전에 상대방과 이 지문을 확인하세요.

# Line under the Recovery key screen's title. { $email } is the Account's email, { $host } the server.
settings-m-keys-for-line = `{ $host }` 서버의 `{ $email }` 계정에 적용돼요.

# Defaults for new Tasks, error line when a change failed. { $error } is the daemon's reason.
settings-m-defaults-change-failed = 기본값을 바꾸지 못했어요. 다시 시도하세요. ({ $error })

# Network settings, error line when a change to the hosts failed. { $error } is the daemon's reason.
settings-m-network-change-failed = 호스트를 변경하지 못했어요. 다시 시도하세요. ({ $error })

# Skills section, error line when turning a Skill on or off failed. { $error } is the daemon's reason.
settings-m-skills-toggle-failed = 스킬을 켜거나 끄지 못했어요. 다시 시도하세요. ({ $error })

# Skills section, error line when deleting a Skill failed. { $error } is the daemon's reason.
settings-m-skills-delete-failed = 스킬을 삭제하지 못했어요. 다시 시도하세요. ({ $error })

# Skills section, error line when reading a Skill failed. { $error } is the daemon's reason.
settings-m-skills-read-failed = 스킬을 읽지 못했어요. ({ $error })

# Storage settings, error line when removing a Task from the Sync server failed. { $error } is the reason.
settings-m-storage-remove-failed = 서버에서 제거하지 못했어요. 다시 시도하세요. ({ $error })

# Storage settings, error line when moving files to the trash failed. { $error } is the reason.
settings-m-storage-trash-failed = 휴지통으로 옮기지 못했어요. 다시 시도하세요. ({ $error })

# Storage settings, error line when moving deleted Tasks' files to the trash failed. { $error } is the reason.
settings-m-storage-bulk-trash-failed = 파일을 휴지통으로 옮기지 못했어요. ({ $error })

# Open at login row, error line when changing the setting failed. { $error } is the reason.
settings-m-open-at-login-change-failed = Concierge의 로그인 시 열기 설정을 바꾸지 못했어요. 다시 시도하세요. ({ $error })

# Open at login row, error line when reading what starts at login failed. { $error } is the reason.
settings-m-open-at-login-read-failed = 로그인 시 시작 항목을 읽지 못했어요. ({ $error })

## Settings panes: General, Hotkeys, Network, Storage, Skills, About, Defaults, Ensemblr Bridge, Connectors, and the parts they share.

# General pane, the Open at login row's description.
settings-general-open-at-login-description = 로그인할 때 Concierge를 시작해요.

# General pane, under the Startup heading (macOS).
settings-general-startup-line-macos = 로그인하면 창을 열지 않고 메뉴 막대에서 Concierge가 시작돼요. 자동화는 이 설정에 관계없이 로그인할 때 실행돼요.

# General pane, under the Startup heading (Linux).
settings-general-startup-line-other = 로그인하면 창을 열지 않고 트레이에서 Concierge가 시작돼요. 자동화는 이 설정에 관계없이 로그인할 때 실행돼요.

# General pane, shown while the system hasn't answered yet.
settings-general-checking = 로그인 시 시작 항목 확인 중…

# General pane, the locked value when a Nix configuration turns Open at login on; keep it short.
settings-general-on = 켬

# General pane, the locked value when a Nix configuration turns Open at login off; keep it short.
settings-general-off = 끔

# General pane, the label of the Open at login row.
settings-general-open-at-login = 로그인 시 열기

# General pane, button that reads the login list again after a failure.
settings-general-try-again = 다시 시도

# General pane, the section heading.
settings-general-startup = 시작

# Settings panes, button that loads a pane again after a failure.
settings-parts-try-again = 다시 시도

# Settings panes, the failure line: what failed, then why. $what is the pane's own sentence, $reason the daemon's words.
settings-parts-failed-with-reason = { $what } ({ $reason })

# About pane, under the name. { $version } is the version number.
settings-about-version = 버전 { $version }

# About pane, row label for the build.
settings-about-build = 빌드

# About pane, row label for how Concierge was installed.
settings-about-installed = 설치 방식

# About pane, row label for who made Concierge.
settings-about-creator = 제작자

# About pane, row label for the application id.
settings-about-app-id = 앱 ID

# About pane, row label for the background service.
settings-about-background-service = 백그라운드 서비스

# About pane, row label for the license.
settings-about-license = 라이선스

# About pane, row label for the Rust crates' licenses.
settings-about-rust-crates = Rust 크레이트

# About pane, heading of the open source software section.
settings-about-open-source = 오픈 소스 소프트웨어

# About pane, button that copies the version info; keep it short.
settings-about-copy-version = 버전 정보 복사

# About pane, shown beside the Copy button for a moment after copying.
settings-about-copied = 복사됨

# About pane, tooltip of the Quit button. { $keys } is the shortcut.
settings-about-quit-tooltip = Concierge 종료 ({ $keys })

# About pane, button that quits the app; keep it short.
settings-about-quit = Concierge 종료

# Connectors pane, heading of the section with the default for every Task.
settings-connectors-default-title = 모든 작업의 기본값

# Connectors pane, shown when reading the Connectors failed, before the reason.
settings-connectors-waiting-failed = 커넥터를 읽지 못했어요

# Connectors pane, shown while the Connectors load.
settings-connectors-waiting-loading = 커넥터를 읽는 중…

# Connectors pane, button that shows or hides how a Connector starts and its tools' own names.
settings-connectors-technical = 기술 상세 정보

# Connectors pane, shown under an open Connector that listed no tools.
settings-connectors-no-tools = 마지막으로 연결했을 때 제공한 도구가 없어요.

# Connectors pane, in an opened Connector that isn't connected and has no known tools.
settings-connectors-tools-once-connected = 연결되면 도구가 표시돼요.

# Connectors pane, button that shows or hides a Connector's tools. { $count } is how many.
settings-connectors-tools-count = 도구 · { $count }개

# Ensemblr Bridge pane, the line under the default section's heading.
settings-ensemblr-default-line = 프로젝트나 작업에서 변경하지 않으면 모든 작업에 적용돼요. 작업에는 연결된 Ensemblr 프로젝트도 필요해요. 프로젝트의 Ensemblr 탭이나 메시지 입력창의 브리지 버튼에서 연결하세요.

# Ensemblr Bridge pane, the line under the Messages heading.
settings-ensemblr-messages-line = Ensemblr 에이전트가 여기에서 선택한 작업에 메시지를 보낼 수 있어요.

# Ensemblr Bridge pane, heading of the section that says how Ensemblr is.
settings-ensemblr-status = 상태

# Ensemblr Bridge pane, heading of the section with the default for every Task.
settings-ensemblr-default-title = 모든 작업의 기본값

# Ensemblr Bridge pane, heading of the section that picks the Task that takes Ensemblr's agents' messages.
settings-ensemblr-messages = 메시지

# Defaults pane, shown when reading the defaults failed, before the reason.
settings-defaults-waiting-failed = 기본값을 읽지 못했어요

# Defaults pane, shown while the defaults load.
settings-defaults-waiting-loading = 기본값을 읽는 중…

# Defaults pane, the Harness row's description.
settings-defaults-harness-line = 새 작업에 사용할 하네스예요. 첫 메시지를 보내기 전까지 바꿀 수 있어요.

# Defaults pane, under the model section's heading.
settings-defaults-model-line = 새 Claude Code 작업에서 사용할 모델과 응답 전 사고 수준이에요. 다른 에이전트의 작업은 각자의 기본값으로 시작해요. 선택한 사고 수준을 지원하지 않는 모델에서는 가장 가까운 수준이 적용돼요.

# Defaults pane, heading of the Access level section.
settings-defaults-access-title = 접근 수준

# Defaults pane, under the Access level heading.
settings-defaults-access-line = 새 작업이 접근할 수 있는 범위예요.

# Defaults pane, heading of the Approval mode section.
settings-defaults-approval-title = 승인 모드

# Defaults pane, under the Approval mode heading. Ask, Auto and Never ask are the mode names.
settings-defaults-approval-line = 새 작업에서 실행하기 전에 물어볼지 정해요. 묻기와 자동에서는 접근 수준을 벗어나는 동작을 하기 전에 확인해요. 묻지 않음에서는 그런 동작이 거부돼요.

# Defaults pane, heading of the Grants section.
settings-defaults-grants-title = 추가 권한

# Defaults pane, under the Grants heading.
settings-defaults-grants-line = 새 작업에서 접근 수준을 넘어 사용할 수 있는 권한이에요.

# Defaults pane, the Model row's description when the chosen model has none.
settings-defaults-model-fallback = 새 작업을 시작할 때 사용할 모델이에요.

# Defaults pane, label of the Model row.
settings-defaults-model = 모델

# Defaults pane, title of the section on the Subagents a Task's agent starts.
settings-defaults-agents-title = 하위 에이전트

# Defaults pane, under that title.
settings-defaults-agents-line = 작업의 에이전트가 일을 나누려고 시작하는 에이전트예요. 바꾼 설정은 이 컴퓨터의 모든 작업에 다음 응답 차례부터 적용돼요.

# Defaults pane, label of the switch that lets a Task's agent start Subagents on other agents than its own, such as Codex from Claude Code.
settings-defaults-cross-harness = 하네스 간 오케스트레이션

# Defaults pane, that switch's description.
settings-defaults-cross-harness-line = 작업의 에이전트가 여기에 설치된 어떤 에이전트로든 하위 에이전트를 시작할 수 있어요. 끄면 자기 하네스로만 시작해요.

# Defaults pane, label of the switch for the Subagents an agent has itself. `{ $harness }` is its name, such as Codex.
settings-defaults-native-subagents = { $harness } 자체 하위 에이전트

# Defaults pane, that switch's description.
settings-defaults-native-subagents-line = { $harness } 에이전트가 자체 도구로도 하위 에이전트를 시작할 수 있어요. 끄면 Concierge를 통해서만 시작해요.

# Defaults pane, label of the row for Muse Code's Contributor mode, a setting of Muse Code's own.
settings-defaults-contributor = Contributor 모드

# Defaults pane, the Contributor mode row's description.
settings-defaults-contributor-line = Muse 구독을 쓰면 Meta가 프롬프트, 코드, 답변을 모델 학습에 쓸 수 있어요. 대신 사용량 한도가 늘어나요.

# Defaults pane, Contributor mode: the choice that follows Muse Code's own setting.
settings-defaults-contributor-as-in-muse = Muse Code 설정대로

# Under that choice in the menu. /settings is a command in Muse Code; keep it.
settings-defaults-contributor-as-in-muse-line = Muse의 /settings에 있는 설정을 따라요.

# Defaults pane, Contributor mode: the choice that turns it off for every Muse Code Task.
settings-defaults-contributor-off = 끔

# Under that choice in the menu.
settings-defaults-contributor-off-line = 작업이 보내는 내용은 Meta가 학습에 쓰지 않아요. 다음에 작업을 시작할 때부터 적용돼요.

# Defaults pane, heading of the model and thinking level section.
settings-defaults-model-title = 모델 및 사고 수준

# Defaults pane, label of the Harness row.
settings-defaults-harness = 하네스

# Defaults pane, label of the Thinking level row.
settings-defaults-thinking = 사고 수준

# Defaults pane, label of the switch that makes a Task's last level or mode the default.
settings-defaults-follow = 마지막으로 선택한 설정 사용

# Hotkeys pane, the recorder's button text while it waits for the new keys; keep it short, it sits in a button.
settings-hotkeys-recording = 새 단축키 누르기 · Esc로 취소

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Linux keyboards.
settings-hotkeys-needs-modifier-linux = Ctrl, Alt 또는 Super와 함께 키를 누르거나 F 키를 사용하세요.

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Mac keyboards.
settings-hotkeys-needs-modifier-mac = Control, Option 또는 Command와 함께 키를 누르거나 F 키를 사용하세요.

# Hotkeys pane, what an unbound global shortcut shows; keep it short.
settings-hotkeys-not-set = 설정되지 않음

# Hotkeys pane, under a global shortcut whose keys change only in the desktop's settings.
settings-hotkeys-change-in-desktop = 데스크톱의 키보드 설정에서 바꿀 수 있어요.

# Hotkeys pane, macOS: under a global shortcut that couldn't be registered.
settings-hotkeys-keys-taken = 다른 앱이 이 단축키를 이미 사용하고 있어요. 메뉴 막대 아이콘에서 빠른 패널을 열 수 있어요.

# Hotkeys pane, macOS: under a shortcut other than the Quick panel's that couldn't be registered.
settings-hotkeys-keys-taken-other = 다른 앱이 이 단축키를 이미 사용하고 있어요.

# Hotkeys pane, heading of the global shortcuts section.
settings-hotkeys-global-title = 전역 단축키

# Hotkeys pane, under the global shortcuts heading.
settings-hotkeys-global-line = 데스크톱에서 관리하는 단축키예요. Concierge가 실행 중일 때 모든 앱에서 사용할 수 있어요.

# Hotkeys pane, macOS: under the global shortcuts heading.
settings-hotkeys-global-line-mac = Concierge가 설정하는 단축키예요. 실행 중일 때 모든 앱에서 사용할 수 있어요.

# Hotkeys pane, heading of the section that picks the key that sends a message.
settings-hotkeys-send-title = 메시지 보내기 키

# Hotkeys pane, under the Send messages with heading.
settings-hotkeys-send-line = 기본 창과 빠른 패널에서 사용해요.

# Hotkeys pane, button that resets every in-app shortcut.
settings-hotkeys-reset-all = 모두 기본값으로 재설정

# Hotkeys pane, heading of the in-app shortcuts section.
settings-hotkeys-in-app-title = 앱 내 단축키

# Hotkeys pane, under the in-app shortcuts heading.
settings-hotkeys-in-app-line = 단축키를 클릭하거나 선택한 뒤 Enter를 누르고, 새 단축키를 입력하세요.

# Hotkeys pane, tooltip of a shortcut's keys button. { $command } is the command's name.
settings-hotkeys-change-for = { $command } 단축키 변경

# Hotkeys pane, tooltip of the button that resets one shortcut. { $keys } are its default keys.
settings-hotkeys-back-to = { $keys } 단축키로 되돌리기

# Hotkeys pane, shown while the global shortcuts are being set up.
settings-hotkeys-setting-up = 설정 중…

# Hotkeys pane, button that opens the desktop's shortcut settings; keep it short.
settings-hotkeys-change = 변경…

# Hotkeys pane, warning when the desktop's shortcut settings couldn't be opened. { $failure } is the reason.
settings-hotkeys-settings-failed = 데스크톱의 단축키 설정을 열지 못했어요. ({ $failure })

# Hotkeys pane, the value of a global shortcut that is turned off; keep it short.
settings-hotkeys-off = 끔

# Hotkeys pane, under a turned-off global shortcut. { $switch } is an environment variable name.
settings-hotkeys-turned-off = { $switch } 설정으로 꺼져 있어요.

# Hotkeys pane, above the command to bind by hand.
settings-hotkeys-bind-by-hand = 데스크톱 설정에서 아래 명령을 단축키에 연결하세요.

# Network pane, button that adds a refused host to the allowed hosts; keep it short.
settings-network-add = 추가

# Network pane, button that hides the refused hosts; keep it short.
settings-network-dismiss = 닫기

# Network pane, heading of the section that lists hosts a Task's proxy refused.
settings-network-refused-title = 작업에서 차단된 호스트

# Network pane, shown in an empty host list the user can add to.
settings-network-none-yet = 아직 없어요.

# Network pane, shown in an empty host list the user can't change.
settings-network-none = 없어요.

# Network pane, heading of the section with the hosts the user allows.
settings-network-your-hosts-title = 사용자 호스트

# Network pane, heading of the section with the hosts each Connector may reach.
settings-network-connectors-title = 커넥터

# Network pane, row label for the hosts every level may reach.
settings-network-every-level = 모든 수준

# Network pane, row label for the hosts Folder access adds.
settings-network-folder-access-adds = 폴더 접근에서 추가 허용

# Network pane, heading of the section with the hosts that are always allowed.
settings-network-built-in-title = 기본 제공

# Network pane, row label for the path of the settings file.
settings-network-file = 파일

# Network pane, row label for the path a settings file link points to.
settings-network-links-to = 연결 대상

# Network pane, button that opens the settings file; keep it short.
settings-network-open-settings-file = 설정 파일 열기

# Network pane, note under the lists. { $path } is where the list is kept; the backticks show it in the code font.
settings-network-kept-in = Concierge는 이 목록을 `{ $path }`에 보관해요.

# Network pane, button that reads the network settings again; keep it short.
settings-network-try-again = 다시 시도

# Network pane, shown when the settings couldn't be read. { $failure } is the reason.
settings-network-load-failed = 네트워크 설정을 읽지 못했어요. 다시 시도하세요. ({ $failure })

# Network pane, shown while the network settings load.
settings-network-loading = 네트워크 설정을 읽는 중…

# Network pane, tooltip of the button that takes a host out of a list.
settings-network-remove = 제거

# Network pane, label before the paths a Connector may read; keep it short, it has a fixed width.
settings-network-reads = 읽기

# Network pane, label before the paths a Connector may write; keep it short, it has a fixed width.
settings-network-writes = 쓰기

# Network pane, Pictures section, the switch row's description.
settings-network-pictures-load-line = 응답에 링크된 이미지를 표시해요. Concierge는 쿠키 없이 보안 연결로 각 이미지를 한 번 가져와 해당 작업에 보관해요. 이 설정이 꺼져 있으면 이미지 불러오기를 선택해야 이미지를 가져와요.

# Network pane, Pictures section, under its heading.
settings-network-pictures-line = 응답의 이미지는 첨부 폴더, 작업의 파일, 웹에서 가져와요.

# Network pane, Pictures section, label of the switch row.
settings-network-pictures-load = 웹에서 이미지 불러오기

# Network pane, heading of the Pictures section.
settings-network-pictures-title = 이미지

# Skills pane, shown when listing the Skills failed, before the reason.
settings-skills-waiting-failed = 스킬 목록을 읽지 못했어요

# Skills pane, shown while the Skills load.
settings-skills-waiting-loading = 스킬을 읽는 중…

# Skills pane, button that starts a new Skill; keep it short.
settings-skills-new = 새 스킬

# Skills pane, heading of the section with the Skills every agent gets.
settings-skills-concierge-title = Concierge 스킬

# Skills pane, heading of the section with the skills each installed agent keeps itself.
settings-skills-harnesses-title = 에이전트 자체 스킬

# Skills pane, button that hides a refusal message; keep it short.
settings-skills-dismiss = 닫기

# Skills pane, under a Skill's description when the Machine has several Accounts. { $account } is the Account's name.
settings-skills-in-account = { $account } 계정에 속함

# Skills pane, tooltip of the button that moves a Skill to another Account.
settings-skills-move = 계정으로 이동…

# Skills pane, tooltip of the button that edits a Skill.
settings-skills-edit = 편집

# Skills pane, tooltip of the button that deletes a Skill. The dots mean a question follows.
settings-skills-delete = 삭제…

# Skills pane, the editor's line under its title. name: and description: are the SKILL.md front matter keys, which stay as they are.
settings-skills-editor-line = SKILL.md 전체 내용이에요. 머리말의 name:은 스킬 이름을, description:은 에이전트가 스킬을 사용할 조건을 지정해요.

# Skills pane, the editor's label before the Account picker.
settings-skills-account = 계정

# Skills pane, editor button that saves the Skill; keep it short.
settings-skills-save = 저장

# Skills pane, editor button that closes the editor without saving; keep it short.
settings-skills-cancel = 취소

# Skills pane, the confirm button of the dialog that deletes a Skill; keep it short.
settings-skills-delete-confirm = 삭제

# Storage pane, shown when measuring failed, before the reason.
settings-storage-waiting-failed = 디스크에 저장된 Concierge 데이터의 크기를 측정하지 못했어요

# Storage pane, shown while the daemon measures.
settings-storage-waiting-loading = 디스크에 저장된 Concierge 데이터의 크기를 측정하는 중…

# Storage pane, label of the measure-again button while it measures; keep it short.
settings-storage-measuring = 측정 중…

# Storage pane, label of the button that measures again; keep it short.
settings-storage-refresh = 새로고침

# Storage pane, button that hides the notices after a move to the trash; keep it short.
settings-storage-dismiss = 닫기

# Storage pane, warning heading over the files the daemon kept. { $what } is a count with its noun, such as "2 files".
settings-storage-stayed = { $what } 항목이 원래 위치에 남았어요.

# Storage pane, the cleanup row's description when no deleted Task has files left.
settings-storage-nothing-to-clean = 정리할 항목이 없어요.

# Storage pane, button that opens the question about cleaning up deleted Tasks; keep it short.
settings-storage-clean-up = 정리…

# Storage pane, label of the cleanup row.
settings-storage-deleted-files = 삭제된 작업의 파일

# Storage pane, heading of the cleanup section.
settings-storage-cleanup-title = 삭제된 작업 정리

# Storage pane, button that opens the question about removing every orphan; keep it short.
settings-storage-remove-all = 모두 제거…

# Storage pane, title of the question about removing every orphan.
settings-storage-remove-orphans-title = 작업에 속하지 않는 파일을 모두 제거할까요?

# Storage pane, heading of the orphans section.
settings-storage-orphans-title = 작업에 속하지 않는 파일

# Storage pane, heading of the speech model section.
settings-storage-speech-title = 음성 모델

# Storage pane, title of the question about cleaning up deleted Tasks.
settings-storage-cleanup-question = 삭제된 작업을 정리할까요?

# Storage pane, tooltip of the button that opens a file or folder.
settings-storage-open = 열기

# Storage pane, tooltip of the button that shows a file or folder in the file manager.
settings-storage-show = 파일 관리자에서 보기

# Storage pane, tooltip of the button that moves a file or folder to the trash.
settings-storage-move-to-trash = 휴지통으로 이동

# Storage pane, title of the question before moving one file or folder to the trash. { $name } is its name.
settings-storage-move-question = '{ $name }' 항목을 휴지통으로 옮길까요?

# Storage pane, button that opens the question about deleting the picked Tasks; keep it short.
settings-storage-delete = 삭제…

# Storage pane, heading of the totals section.
settings-storage-on-disk = 디스크 사용량

# Storage pane, small text after the total size, as in "1.2 GB in total".
settings-storage-in-total = 합계

# Storage pane, the confirm button of the question about moving files to the trash; keep it short.
settings-storage-confirm-trash = 휴지통으로 이동

# Storage pane, the confirm button of the question about deleting the picked Tasks; keep it short.
settings-storage-confirm-delete = 삭제

# Storage pane, beside a Task in the delete question when the Task is already deleted.
settings-storage-deleted-already = 이미 삭제됨

# Storage pane, under the list in the trash questions. { $summary } is a count and a size, such as "3 items, 2.1 MB".
settings-storage-total = 합계 · { $summary }

# Storage pane, shown in the Tasks list when the filters match no Task.
settings-storage-no-match = 일치하는 작업이 없어요.

# Storage pane, shown in the Tasks list when the Tasks that remain keep no files.
settings-storage-no-files = 디스크에 데이터를 보관하는 작업이 없어요.

# Storage pane, shown in the Tasks list when there are no Tasks.
settings-storage-no-tasks = 아직 작업이 없어요.

# Storage pane, heading of the Tasks section.
settings-storage-tasks-title = 작업

# Storage pane, label before the sort buttons.
settings-storage-sort-by = 정렬 기준

# Storage pane, button on a deleted Task that removes it from the Sync server.
settings-storage-remove-from-server = 서버에서 제거

# Storage pane, the confirm button of the question about removing a Task from the Sync server; keep it short.
settings-storage-remove = 제거

# Storage pane, small mark beside a deleted Task's title; keep it short.
settings-storage-deleted = 삭제됨

# Storage pane, shown under an open Task that keeps no files.
settings-storage-nothing-on-disk = 디스크에 보관된 항목이 없어요.

# Settings, the line under the Ensemblr Bridge page's title.
settings-view-ensemblr-intro = 여기에서 작업이 Ensemblr 에이전트를 시작하고 제어할 수 있어요. Ensemblr 에이전트도 작업에 메시지를 보낼 수 있어요.

# Settings, tooltip of the Back button in the narrow header. (Esc) is the key that does the same.
settings-view-back-tip = 뒤로 (Esc)

# Settings, the word before the section's name in the narrow header; keep it short.
settings-view-title = 설정

# Settings, the Back button at the top of the section list; keep it short.
settings-view-back = 뒤로

## Settings, General pane: the Language section (ADR 0212).

# General pane, heading of the Language section.
settings-language-title = 언어

# General pane, the label of the row that picks the language.
settings-language-row = 언어

# General pane, the line under the Language row's label.
settings-language-description = Concierge에 표시할 언어예요.

# General pane, first choice of the language picker: follow the computer's language. Other choices are language names in their own language and are not translated.
settings-language-system = 시스템 설정 따르기

# General pane, heading of the dictation section.
settings-dictation-title = 받아쓰기

# General pane, label of the row that picks the speech model dictation uses.
settings-dictation-model = 음성 모델
