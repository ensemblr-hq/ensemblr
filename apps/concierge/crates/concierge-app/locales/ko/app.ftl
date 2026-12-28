## The app shell: the tray icon, and the notices the app raises when a request fails.

# The tray menu's first item: brings the Main window forward.
app-tray-open = Concierge 열기
# The tray menu's item that opens the Quick panel.
app-tray-quick-panel = 빠른 패널
# The tray menu's item that starts a new Chat.
app-tray-new-chat = 새 채팅
# The tray menu's item that opens Settings.
app-tray-settings = 설정…
# The tray menu's last item: the only way to end the app (it keeps running with its windows closed).
app-tray-quit = 종료
# The tray icon's tooltip while Tasks wait for the user to allow something or answer.
app-tray-waiting = 확인이 필요한 작업 { $count }개

# The error notice or empty-state line when a request has no daemon to go to.
app-cant-reach-concierge-in-the-background = 백그라운드의 Concierge에 연결할 수 없어요.

# The notice when a Task is started while another is still being started.
app-concierge-is-already-starting-a-task = Concierge에서 이미 작업을 시작하고 있어요.

# The start of a failure notice: starting a new Chat failed. A reason follows it.
app-couldnt-start-a-chat = 채팅을 시작하지 못했어요

# The start of a failure notice: starting a Cowork task failed. A reason follows it.
app-couldnt-start-a-cowork-task = 협업 작업을 시작하지 못했어요

# The start of a failure notice: starting a Task in a Project failed. A reason follows it.
app-couldnt-start-a-task = 작업을 시작하지 못했어요

# A failure notice: what failed (a sentence without its full stop, one of the "Couldn't ..." messages), then the reason from the daemon.
app-failed-try-again = { $failure }. 다시 시도하세요. ({ $error })

# The start of a failure notice: saving an Automation failed. A reason follows it.
app-couldnt-save-the-automation = 자동화를 저장하지 못했어요

# The start of a failure notice: turning an Automation on failed. A reason follows it.
app-couldnt-enable-the-automation = 자동화를 켜지 못했어요

# The start of a failure notice: turning an Automation off failed. A reason follows it.
app-couldnt-disable-the-automation = 자동화를 끄지 못했어요

# The start of a failure notice: renaming an Automation failed. A reason follows it.
app-couldnt-rename-the-automation = 자동화 이름을 바꾸지 못했어요

# The start of a failure notice: moving an Automation failed. A reason follows it.
app-couldnt-move-the-automation = 자동화를 이동하지 못했어요

# The start of a failure notice: deleting an Automation failed. A reason follows it.
app-couldnt-delete-the-automation = 자동화를 삭제하지 못했어요

# The start of a failure notice: starting a Run of an Automation failed. A reason follows it.
app-couldnt-start-a-run = 실행을 시작하지 못했어요

# The start of a failure notice: making a new secret for an Automation's trigger failed. A reason follows it.
app-couldnt-make-a-new-secret = 새 시크릿을 만들지 못했어요

# The notice when the Task's Project is gone from the daemon, so its folder can't be opened.
app-this-task-isnt-in-a-project-any = 이 작업은 더 이상 프로젝트에 속하지 않아요.

# The start of a failure notice: opening a folder in the file manager failed. A reason follows it.
app-couldnt-open-the-file-manager = 파일 관리자를 열지 못했어요

# The start of a failure notice: opening a file failed. A reason follows it.
app-couldnt-open-the-file = 파일을 열지 못했어요

# The start of a failure notice: showing a file in its folder failed. A reason follows it.
app-couldnt-show-the-file-in-its-folder = 파일이 있는 폴더를 열지 못했어요

# The notice when a file the user asked to open is gone. `name` is its file name.
app-file-gone = 디스크에 { $name } 파일이 없어요. 파일이 이동됐거나 삭제됐을 수 있어요.

# What the picker says about a Share for a Task the daemon doesn't have. `task` is its id.
app-no-such-task = Concierge에 { $task } 작업이 없어요. 다른 작업을 선택하세요.

# The reason shown when Settings can't open the global shortcuts' settings because the shortcut service isn't running. Lowercase: it follows a lead-in.
app-global-shortcuts-not-running = 전역 단축키가 작동하지 않아요

# The start of a failure notice: restarting the daemon's service failed. A reason follows it.
app-couldnt-restart-the-service = 서비스를 다시 시작하지 못했어요

# The notice when a file chosen as a Skill couldn't be added. `name` is its file name, `reason` why.
app-couldnt-add-skill = { $name } 파일을 스킬에 추가하지 못했어요. ({ $reason })

# Why a chosen file isn't added as a Skill. Lowercase: it follows a lead-in.
app-skill-too-big = 파일이 너무 커서 스킬로 추가할 수 없어요

# The start of a failure notice: renaming a Task failed. A reason follows it.
app-couldnt-rename-the-task = 작업 제목을 바꾸지 못했어요

# The start of a failure notice: pinning a Task failed. A reason follows it.
app-couldnt-pin-the-task = 작업을 고정하지 못했어요

# The start of a failure notice: unpinning a Task failed. A reason follows it.
app-couldnt-unpin-the-task = 작업 고정을 해제하지 못했어요

# The start of a failure notice: moving a Task failed. A reason follows it.
app-couldnt-move-the-task = 작업을 이동하지 못했어요

# The start of a failure notice: deleting a Task failed. A reason follows it.
app-couldnt-delete-the-task = 작업을 삭제하지 못했어요

# The start of a failure notice: creating a Project failed. A reason follows it.
app-couldnt-create-the-project = 프로젝트를 만들지 못했어요

# The start of a failure notice: renaming a Project failed. A reason follows it.
app-couldnt-rename-the-project = 프로젝트 이름을 바꾸지 못했어요

# The start of a failure notice: deleting a Project failed. A reason follows it.
app-couldnt-delete-the-project = 프로젝트를 삭제하지 못했어요

# The start of a failure notice: moving a Project failed. A reason follows it.
app-couldnt-move-the-project = 프로젝트를 이동하지 못했어요

# The start of a failure notice: attaching a Folder to a Project failed. A reason follows it.
app-couldnt-attach-the-folder = 폴더를 첨부하지 못했어요

# The start of a failure notice: detaching a Folder from a Project failed. A reason follows it.
app-couldnt-detach-the-folder = 폴더를 분리하지 못했어요

# The start of a failure notice: mapping a Folder to a place on this computer failed. A reason follows it.
app-couldnt-map-the-folder = 폴더 경로를 연결하지 못했어요

# The start of a failure notice: forgetting where a Folder is on this computer failed. A reason follows it.
app-couldnt-forget-where-the-folder-is = 폴더 경로 연결을 해제하지 못했어요

# The start of a failure notice: opening a Project's Instructions failed. A reason follows it.
app-couldnt-open-the-instructions = 지침을 열지 못했어요

# The notice when something is asked of Concierge before its setup is finished.
app-concierge-isnt-set-up-yet-finish-on = Concierge 설정이 아직 끝나지 않았어요. 먼저 설정 화면에서 설정을 완료하세요.

# The start of a failure notice: starting the install of Claude Code failed. A reason follows it.
app-couldnt-start-installing = 설치를 시작하지 못했어요

# The start of a failure notice: stopping the install of Claude Code failed. A reason follows it.
app-couldnt-stop-installing = 설치를 중지하지 못했어요

# The start of a failure notice: starting Claude's sign-in failed. A reason follows it.
app-couldnt-start-signing-in = 로그인을 시작하지 못했어요

# The start of a failure notice: cancelling Claude's sign-in failed. A reason follows it.
app-couldnt-cancel-signing-in = 로그인을 취소하지 못했어요

# The name of the global shortcut that opens or closes the Quick panel, in the desktop's own shortcut settings.
app-open-or-close-the-concierge-quick-panel = Concierge 빠른 패널 열기 또는 닫기

# The name of the global shortcut that sends the copied text to Concierge (macOS), in the desktop's shortcut settings.
app-send-copied-text-to-concierge = 복사한 텍스트를 Concierge로 보내기

# The name of the global shortcut that sends the selected text to Concierge (Linux), in the desktop's shortcut settings.
app-send-selection-to-concierge = 선택 항목을 Concierge로 보내기

# Why the daemon can't start: the app's code signature was refused. Shown in Settings after a lead-in.
app-bad-signature = macOS에서 이 앱의 서명을 허용하지 않아요. Concierge를 다시 설치하세요

# A refusal from macOS's background-service manager. `said` is the system's description, `code` its error code to look up.
app-service-error = { $said } (SMAppService 오류 { $code })

# Why the daemon can't start from an app without its launch agent. Shown in Settings after a lead-in.
app-missing-part = Concierge에 필요한 구성 요소가 빠져 있어요. 앱을 다시 설치하세요

# Why the daemon doesn't start while the user has its launch agent turned off. `where` names the macOS settings page.
app-agent-turned-off = Concierge의 백그라운드 실행이 허용되지 않았어요. { $where }에서 허용하세요

# Shown when a pasted picture can't be kept (Linux). The two names are environment variables and stay as written.
app-nowhere-for-pictures-linux = XDG_CACHE_HOME과 HOME이 모두 설정되지 않아 붙여넣은 이미지를 저장할 곳이 없어요.

# Shown when a pasted picture can't be kept (macOS). HOME is an environment variable and stays as written.
app-nowhere-for-pictures-macos = HOME이 설정되지 않아 붙여넣은 이미지를 저장할 곳이 없어요.

# Shown when a picture can't be copied because the desktop has no clipboard Concierge can reach.
app-no-clipboard = 데스크톱이 Wayland 데이터 제어와 X11을 모두 지원하지 않아 이미지를 클립보드에 복사할 수 없어요.

# What the Automation form says once a save went through.
app-saved = 저장했어요.

# What the Automation form says once Run now started a Run on this computer.
app-started-a-run-it-shows-under-runs = 실행을 시작했어요. 실행 탭에서 확인할 수 있어요.

# What the Automation form says once its trigger's secret was replaced.
app-made-a-new-secret-the-old-one = 새 시크릿을 만들었어요. 기존 시크릿은 더 이상 사용할 수 없어요.

# What the Automation editor says when there is nowhere to write the prompt file.
app-concierge-cant-find-your-cache-directory-so = Concierge에서 캐시 디렉터리를 찾지 못해 편집기에서 프롬프트를 열 수 없어요.

# The start of a failure notice: opening an Automation's prompt in the user's editor failed. A reason follows it.
app-couldnt-open-the-prompt-in-your-editor = 편집기에서 프롬프트를 열지 못했어요

# What the Automation editor says once it took in a save from the user's editor.
app-took-in-the-prompt-you-saved-in = 편집기에서 저장한 프롬프트를 가져왔어요. 저장을 누르면 보관돼요.

app-couldnt-read-the-prompt-you-saved = 편집기에 저장한 프롬프트를 읽을 수 없습니다

# The notice when the composer's @ file search failed. `error` says why.
app-couldnt-look-for-files = 파일을 찾지 못했어요. ({ $error })

# The start of a failure notice: sending the user's answer to a Computer use request failed. A reason follows it.
app-couldnt-send-your-answer = 답변을 보내지 못했어요

# The start of a failure notice: stopping a Computer use session failed. A reason follows it.
app-couldnt-stop-computer-use = 컴퓨터 사용을 중지하지 못했어요

# The start of a failure notice: starting a Computer use session failed. A reason follows it.
app-couldnt-start-computer-use = 컴퓨터 사용을 시작하지 못했어요

# What "Couldn't change ..." names when several Connectors were changed at once. Lowercase: it sits inside a sentence.
app-the-connectors = 커넥터

# The notice when saving a Connector's setting failed. `subject` is the Connector's name, or "the Connectors"; `error` says why.
app-couldnt-change-connectors = { $subject } 설정을 변경하지 못했어요. 다시 시도하세요. ({ $error })

# The notice when reading Ensemblr's Projects failed. `what` is the sentence saying it, `error` why.
# Same as English.
app-links-read-failed = { $what }. ({ $error })

# The folder chooser's confirm button (it attaches the chosen Folder).
app-attach = 첨부

# What the UI says when the folder chooser can't open on Linux. The portal package names stay as written.
app-no-file-chooser-linux = Concierge에서 파일 선택 창을 열지 못했어요. xdg-desktop-portal-gtk 또는 xdg-desktop-portal-kde처럼 파일 선택을 지원하는 XDG 데스크톱 포털을 설치하세요.

# What the UI says when the folder chooser can't open on macOS.
app-no-file-chooser-macos = Concierge에서 파일 선택 창을 열지 못했어요.

# What a picture's placeholder says when the daemon couldn't be asked about it.
app-couldnt-ask-for-it-it-shows-once = 요청하지 못했어요. Concierge에 다시 연결하면 표시돼요.

# Why a picture isn't shown: it is outside the Task's Folders.
app-picture-its-outside-this-tasks-folders = 이 작업에 첨부된 폴더 밖에 있어요.

# Why a picture isn't shown: loading pictures from the web is off.
app-picture-pictures-from-the-web-are-off-in = 설정에서 웹 이미지가 꺼져 있어요.

# Why a picture isn't shown: its web address isn't https.
app-picture-its-address-isnt-secure-so-it-wasnt = 주소가 안전하지 않아 불러오지 않았어요.

# Why a picture isn't shown: the Task's Access level can't reach the web.
app-picture-this-tasks-access-level-doesnt-reach-the = 이 작업의 접근 수준에서는 웹에 접근할 수 없어요.

# Why a picture isn't shown: the file doesn't exist.
app-picture-theres-no-such-file = 파일이 없어요.

# Why a picture isn't shown: the file is over the size limit.
app-picture-its-larger-than-10-mb = 파일이 10 MB보다 커요.

# Why a picture isn't shown: the file isn't an image.
app-picture-it-isnt-a-picture = 이미지 파일이 아니에요.

# Why a picture isn't shown: the address didn't answer.
app-picture-couldnt-reach-it = 이미지에 접근하지 못했어요.

# Why a picture isn't shown: its address is on the local network, which answers can't reach.
app-picture-local-address = 이 컴퓨터의 네트워크에 있는 주소라 응답에서 접근할 수 없어요.

# What the dialog says when the Accounts pane was busy at its last step.
app-another-request-about-the-accounts-is-running = 다른 계정 관련 요청을 처리 중이에요. 잠시 후 다시 시도하세요.

# The notice when deleting a Memory file failed. `name` is the file's name, `error` why.
app-couldnt-delete-memory-file = { $name } 파일을 삭제하지 못했어요. 다시 시도하세요. ({ $error })

# The start of a failure notice: changing the Task's model failed. A reason follows it.
app-couldnt-change-the-model = 모델을 변경하지 못했어요

# The start of a failure notice: changing the Task's thinking level failed. A reason follows it.
app-couldnt-change-the-thinking-level = 사고 수준을 변경하지 못했어요

# The start of a failure notice: changing the Task's agent (Harness) failed. A reason follows it.
app-couldnt-change-the-agent-for-this-task = 이 작업의 에이전트를 변경하지 못했어요

# The start of a failure notice: changing which Account a Task syncs to failed. A reason follows it.
app-couldnt-change-where-this-task-syncs = 이 작업의 동기화 위치를 변경하지 못했어요

# The start of a failure notice: changing the Task's Access level; `access` is the level's name failed. A reason follows it.
app-couldnt-change-access = 접근 수준을 { $access }(으)로 변경하지 못했어요

# The start of a failure notice: turning a Grant on for a Task failed. A reason follows it.
app-couldnt-switch-grant-on = { $grant } 권한을 켜지 못했어요

# The start of a failure notice: turning a Grant off for a Task failed. A reason follows it.
app-couldnt-switch-grant-off = { $grant } 권한을 끄지 못했어요

# The open panel's button when Open with… asks which app to use.
app-open = 열기

# What the Share picker says when there is nothing to send.
app-theres-nothing-to-share = 공유할 내용이 없어요.

# What the Share picker says when the shortcut found no selected text and the clipboard is empty.
app-no-text-is-selected-and-the-clipboard = 선택된 텍스트가 없고 클립보드에도 텍스트가 없어요.

# Notice when the AppImage couldn't install itself as the app started. { $reason } is the system's own error, in English.
app-couldnt-set-up-start-at-login = Concierge를 로그인 시 열리도록 설정하지 못했어요. 다시 시도하려면 터미널에서 --install 옵션으로 AppImage를 실행하세요. ({ $reason })
