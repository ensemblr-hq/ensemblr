## The composer: its buttons, popups, strips, the model picker's words, and the dialogs that move things between Accounts.

# The composer button that opens the file chooser. Tooltip.
composer-attach-files = 파일 첨부
# The Remove button on an Attachment chip. Tooltip.
composer-attachment-remove = 이 첨부 제거
# The composer's Stop button, while a turn runs. Tooltip and accessibility label.
composer-stop = 중지
# The composer's Send button. Accessibility label; the tooltip is the send key.
composer-send = 보내기

# What the empty field says: $agent is the Harness's agent name, such as Claude. Keep it on one line.
composer-placeholder = { $agent }에게 무엇이든 물어보세요. 명령은 /, 파일은 @를 입력하세요.

# Shown when a directory is dropped on the composer.
composer-attachments-no-folders = 메시지에 폴더를 넣을 수 없어요. 입력창 아래의 +로 작업에 첨부하세요.

# Shown when a directory is dropped on the Quick panel, which has no button that attaches a Folder.
composer-attachments-no-folders-quick = 메시지에 폴더를 넣을 수 없어요. 기본 창에서 작업을 열고 거기에 첨부하세요.

# Shown when more files are added than a message takes. $max is the limit.
composer-attachments-too-many = 메시지 하나에 최대 { $max }개까지 첨부할 수 있어요.

## The "/" and "@" popups.

# The tag on a slash command that only works in Claude Code's terminal; keep it short.
composer-popup-terminal-only = 터미널에서만 사용
# The file popup, while the first search runs.
composer-popup-searching = 파일 찾는 중…
# The file popup, when nothing matched.
composer-popup-no-files = 파일 없음
# What the "@" popup calls where a file was found; keep it short.
composer-place-folder = 폴더
composer-place-project = 프로젝트
composer-place-scratch = 작업 전용 공간
composer-place-output = 결과 파일
composer-place-home = 홈 폴더

## The model picker.

# What the model picker says for a model or thinking level left to the Harness when it can't name it.
composer-model-default = 기본값
# The model button's tooltip before the Harness has started and listed its models. $agent is the Harness's agent name.
composer-model-tip-empty = { $agent } 에이전트가 시작되면 모델이 표시돼요
# The model button's tooltip once models are listed.
composer-model-tip = 이 작업의 다음 메시지부터 적용할 모델과 사고 수준
# The picker's empty state. $agent is the Harness's agent name.
composer-model-empty = { $agent } 에이전트가 시작되면 모델이 표시돼요.
# Why another Harness's models can't be picked once the Task has sent. $harness is the Harness's name.
composer-model-held = { $harness } 하네스를 사용하려면 새 작업을 시작하세요
# The picker's footer menu heading for the Task's Access level.
composer-footer-access = 접근 수준
# The picker's footer menu heading for the Task's Approval mode.
composer-footer-approval = 승인 모드

## The context window meter.

# The meter popover's title.
composer-context-title = 컨텍스트 창
# How much of the context window is used. $percent is a whole number.
composer-context-used = { $percent }% 사용

## The Folders this Machine hasn't mapped, above the composer.

# What the strip says when the daemon refused a message for Folders it can't name here.
composer-unmapped-refused = 이 기기에 없는 폴더가 있어요.
# The strip's button that sends the message anyway, when one Folder is unmapped.
composer-unmapped-send-without-one = 제외하고 보내기
# The same button when several Folders are unmapped.
composer-unmapped-send-without-many = 제외하고 보내기
# The button that asks for the directory a Folder is in here, when several Folders are listed. $name is the Folder's name.
composer-unmapped-map-named = { $name } 경로 연결…
# The same button when one Folder is listed.
composer-unmapped-map = 경로 연결…
# That button's tooltip for a Folder attached on another Machine. $machine is that Machine's name, $path where it sits.
composer-unmapped-attached-on = { $machine } 기기에서 { $path } 경로로 첨부함

## The voice button's status line.

# A failed dictation's button that tries again.
composer-voice-retry = 다시 시도
# A failed dictation's button that downloads the speech model again.
composer-voice-redownload = 다시 다운로드

## The Ensemblr Bridge strip.

# The button that opens Settings' Ensemblr Bridge section; keep it short.
composer-bridge-defaults = 기본값…
# That button's tooltip.
composer-bridge-defaults-tip = 설정의 Ensemblr 브리지 열기

## Where a Task syncs: the Account chip and its menu, and the sign-out and move dialogs.

# The line under This Machine only in a picker.
composer-placement-this-machine-detail = 이 기기에만 남아요. 동기화 서버로 보내지 않아요.
# What a group, a picker or a mark calls a thing whose Account this Machine has left.
composer-placement-unknown-account = 다른 계정
# The composer's Account chip tooltip, after the Account's name and detail.
composer-placement-chip-tooltip = 이 작업을 동기화할 위치예요. 보내기 전에 설정하세요.
# The name of the place for things that never sync.
composer-placement-this-machine-only = 이 기기에서만
# The line under an Account this Machine has left, in a picker.
composer-placement-account-gone = 이 기기는 더 이상 이 계정에 로그인되어 있지 않아요.
# The line under an Account that has an Alias. $email is its address, $host its server.
composer-placement-detail-alias = { $host }의 { $email } 계정
# The line under an Account in a picker. $host is its server.
composer-placement-detail-syncs = { $host } 서버를 통해 동기화

# A count in the sign-out line.
composer-placement-count-project = 프로젝트 { $count }개
composer-placement-count-task = 작업 { $count }개
composer-placement-count-automation = 자동화 { $count }개
composer-placement-count-skill = 스킬 { $count }개
# Joins the counts in the sign-out line. $rest is the earlier counts, already separated by commas.
composer-placement-list-end = { $rest } 및 { $last }

# The sign-out dialog's line when nothing of the Account is here.
composer-placement-leaving-none = 이 기기에 이 계정의 데이터가 없어요.
# What signing out removes. $list is the counts, such as "2 Projects and 1 Task". The Sync server keeps them.
composer-placement-leaving-kept = { $list } 항목이 이 기기에서 제거돼요. 동기화 서버에 보관되며 복구 키로 다시 로그인하면 돌아와요.
# The same when a Project is among them.
composer-placement-leaving-kept-projects = { $list } 항목이 이 기기에서 제거돼요. 동기화 서버에 보관되며 복구 키로 다시 로그인하면 돌아와요. 프로젝트에 속한 작업, 메모리, 자동화도 함께 제거돼요.
# What signing out removes when this is the Account's last Machine, so the server keeps nothing.
composer-placement-leaving-last = { $list } 항목이 이 기기에서 제거돼요.
# The same when a Project is among them.
composer-placement-leaving-last-projects = { $list } 항목이 이 기기에서 제거돼요. 프로젝트에 속한 작업, 메모리, 자동화도 함께 제거돼요.

# The warning when this Machine is the Account's last.
composer-placement-last-machine = 이 계정의 마지막 기기예요. 로그아웃하면 동기화 서버에서 계정과 계정의 모든 데이터가 삭제돼요. 되돌릴 수 없어요.
# The warning when the server's list of Machines hasn't been read.
composer-placement-last-machine-maybe = 동기화 서버에서 기기 목록을 받지 못했어요. 이 기기가 계정의 마지막 기기일 수 있어요. 마지막 기기라면 로그아웃할 때 동기화 서버에서 계정과 계정의 모든 데이터가 삭제돼요. 되돌릴 수 없어요.
# The sign-out dialog's title. $account is the Account's address.
composer-placement-sign-out-question = { $account } 계정에서 로그아웃할까요?
# The sign-out dialog's title once the sign-out failed.
composer-placement-sign-out-failed = { $account } 계정에서 로그아웃하지 못했어요
# The sign-out dialog's checkbox, followed by a picker of where to move things.
composer-placement-move-first = 먼저 이동할 위치
# The sign-out dialog's body while it counts what leaves.
composer-placement-counting = 이 기기에서 제거할 항목을 세는 중…
# The sign-out dialog's button while things move. $done is the one being moved, $total how many.
composer-placement-signing-progress = { $total }개 중 { $done }개 이동 완료…
# The sign-out dialog's button while it signs out.
composer-placement-signing-out = 로그아웃 중…
# The sign-out dialog's button when this is the Account's last Machine.
composer-placement-sign-out-delete = 로그아웃하고 계정 삭제
# The sign-out dialog's button.
composer-placement-sign-out = 로그아웃

# The move dialog's line for a Project: what moves with it. Nothing is removed from a server.
composer-placement-move-project = 작업, 지침, 메모리, 자동화도 함께 이동해요.
# The same for a Project that syncs through $host, whose first copy is removed.
composer-placement-move-project-removed = 작업, 지침, 메모리, 자동화도 함께 이동해요. { $host }에서는 영구적으로 제거돼요.
# The move dialog's line for an Automation.
composer-placement-move-automation = 실행 기록도 함께 이동해요.
# The same for an Automation that syncs through $host.
composer-placement-move-automation-removed = 실행 기록도 함께 이동해요. { $host }에서는 영구적으로 제거돼요.
# The move dialog's line for a Task or a Skill that syncs through $host.
composer-placement-move-removed = { $host }에서 영구적으로 제거돼요.
# The move dialog's title. $name is the thing's name.
composer-placement-move-question = '{ $name }' 이동
# The move dialog's title once the move failed.
composer-placement-move-failed = '{ $name }' 항목을 이동하지 못했어요
# The move dialog's label before the picker of where to move to.
composer-placement-move-to = 이동할 위치
# The move dialog's button while it moves.
composer-placement-moving = 이동 중…
# The move dialog's button after a refusal.
composer-placement-move-retry = 다시 시도
# The move dialog's button.
composer-placement-move = 이동

# The strip above the composer for a message that takes files from another Account's things to the Task's server. $count is the number of files, $from picks the source (machine, others or account), $name is the Account's name, $host the server.
composer-placement-reach = { $from ->
    [machine] 이 기기에서만 보관하는 파일
    [others] 다른 계정의 파일
   *[account] { $name } 계정의 파일
} { $count }개를 이 메시지와 함께 { $host } 서버로 보내요.

## The Quick panel, the file right-click menu and the daemon start notices.

# Quick panel, Account picker button tooltip. $account is the Account the next click moves to.
composer-quick-account-tip = 이 채팅을 동기화할 위치예요. 클릭하면 { $account } 계정으로 바뀌어요.

# Quick panel, line under the box while no Harness is set up.
composer-quick-setup-missing = Concierge 설정이 아직 끝나지 않았어요.

# Quick panel, button beside that line; opens Concierge's Setup screen. Keep it short.
composer-quick-setup-open = Concierge 열기

# Quick panel, button that moves the Chat to the Main window. Keep it short.
composer-quick-pop-out = 별도 창으로 열기

# Quick panel, the agent's name before the daemon names a Harness; the subject of the sentences below.
composer-quick-agent-generic = 에이전트

# Quick panel, working line while the agent has not answered yet. $agent is its name.
composer-quick-thinking = { $agent }이(가) 생각 중이에요…

# Quick panel, card title when the Chat waits for a permission. $agent is its name.
composer-quick-permission-title = { $agent }이(가) 계속하려면 권한이 필요해요

# Quick panel, the card's explanation.
composer-quick-permission-why = 기본 창에서 답변하세요.

# Quick panel, the card's button; opens the permission in the Main window.
composer-quick-permission-review = 권한 검토

# File menu, item that opens the file.
composer-menu-open = 열기

# File menu, item that shows the file in the file manager.
composer-menu-show-in-folder = 폴더에서 보기

# File menu, item that asks which app opens the file.
composer-menu-open-with = 다음으로 열기…

# File menu, item that puts the file's path on the clipboard.
composer-menu-copy-path = 경로 복사

# File menu, item that puts the picture on the clipboard.
composer-menu-copy-image = 이미지 복사

# File menu, item that makes a SKILL.md a new Skill.
composer-menu-add-to-skills = 스킬에 추가…

# File menu, greyed-out line when the file is gone.
composer-menu-missing = 디스크에 이 파일이 없어요

# Error notice when copying a picture fails. $reason is the system's reason.
composer-menu-copy-image-failed = 이미지를 복사하지 못했어요. 다시 시도하세요. ({ $reason })

# Settings note under Restart on macOS: what restarting goes through.
composer-parts-service-restarts-launchd = 데몬의 launchd 에이전트를 다시 시작해요.

# Settings note under Restart on Linux: what restarting goes through.
composer-parts-service-restarts-systemd = 데몬의 systemd 사용자 유닛을 다시 시작해요.

# Notice title when the app could not start the daemon.
composer-parts-service-failed-title = Concierge를 백그라운드에서 시작하지 못했어요.

# Notice detail. $reason is why it failed.
composer-parts-service-failed-detail = 다시 시도하거나 기다리세요. Concierge에서 계속 다시 시도해요. ({ $reason })

# Notice title when the daemon starts but keeps stopping.
composer-parts-service-stopping-title = Concierge가 백그라운드에서 계속 중지돼요.

# Notice detail. $log says where to look: a file path on macOS, a command on Linux.
composer-parts-service-stopping-detail = 다시 시도하세요. 계속 중지되면 { $log } 로그에서 원인을 확인할 수 있어요.

# Notice title while the app starts the daemon.
composer-parts-service-starting = Concierge 시작 중…

# Shown in the history when Edit can't put a message back. $held is how many Attachments the message box holds, $most how many a message takes.
composer-too-many-attachments = 메시지 입력창에 첨부가 { $held }개 있지만 메시지 하나에는 최대 { $most }개까지 넣을 수 있어요. 일부를 제거한 뒤 편집을 다시 선택하세요.
