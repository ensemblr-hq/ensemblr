## Environments: Settings' pane, the Add dialog, ssh's questions, the version-mismatch screens and the sidebar's section.

# The line under the pane's title.
environments-pane-line = Ensemblr가 작업하는 기기예요. 각 기기에서 Ensemblr를 별도로 실행해요.
# The own Environment, on a Mac.
environments-this-machine-mac = 이 Mac
# The own Environment, on Linux.
environments-this-machine-other = 이 컴퓨터
# The section holding the list.
environments-list-title = 내 기기
# The pane's add button.
environments-add = 환경 추가…
# Its tooltip.
environments-add-tip = SSH로 다른 기기 연결
# What the own Environment's route says.
environments-route-own = 이 기기에서
# A fact value when nothing is known yet.
environments-unknown = 아직 알 수 없음
# The row's Reconnect button, an icon: its tooltip.
environments-reconnect = 다시 연결
# The row's ⋯ button: its tooltip.
environments-more = 추가 동작
# The ⋯ menu: show the log.
environments-show-log = 로그 표시
# Hide it.
environments-hide-log = 로그 숨기기
# Edit the entry.
environments-edit = 편집…
# Remove the entry.
environments-remove = 제거…
# Nothing in the log yet.
environments-log-empty = 표시할 로그가 없어요. 해당 기기의 Ensemblr가 아직 메시지를 보내지 않았어요.
# The empty list, under the own row.
environments-none-added = 아직 다른 기기가 없어요. 기기를 추가해 에이전트를 실행하고 여기서 작업해 보세요.
# What it explains.
environments-remove-body = Ensemblr가 이 기기에 더 이상 연결하지 않아요. 기기의 워크스페이스와 세션은 그대로 남으며, 언제든 다시 추가할 수 있어요.
# Its button.
environments-remove-ok = 제거
# The Cancel button.
environments-cancel = 취소
# How an Environment stands, as the chip says.
environments-state-ready = 연결됨
# Connecting.
environments-state-connecting = 연결 중
# Can't be reached.
environments-state-unreachable = 연결할 수 없음
# Needs an update.
environments-state-update = 업데이트 필요
# Its title.
environments-add-title = 환경 추가
# Its title while editing.
environments-edit-title = 환경 편집
# What it is.
environments-add-body = Ensemblr는 사용자의 SSH 설정으로 로그인하므로 ~/.ssh/config에 등록한 호스트를 그대로 사용할 수 있어요. 대상 기기에 Ensemblr가 설치되어 있어야 해요.
# Field label.
environments-field-host = 호스트
# Its placeholder.
environments-field-host-placeholder = build-box 또는 build.example.com
# Field label.
environments-field-user = 사용자
# Field label.
environments-field-port = 포트
# Placeholder.
environments-field-optional = 선택 사항
# Field label.
environments-field-key = 키 파일
# The key file's picker.
environments-key-choose = 선택
# No key file.
environments-key-none = 기본 키 또는 SSH 에이전트 사용
# The Advanced disclosure.
environments-advanced = 고급
# The remote command.
environments-field-command = 원격 명령
# Its note.
environments-field-command-note = 비워 두면 대상 기기에서 Ensemblr를 자동으로 찾아요.
# The connect button.
environments-connect = 연결
# While dialing.
environments-connecting = 연결 중…
# After a successful connection: the save button.
environments-save = 추가
# Save after editing.
environments-save-edit = 저장
# Try again after a failure.
environments-try-again = 다시 시도
# The failure's title.
environments-failed = 연결하지 못했어요
# What a form problem says.
environments-problem-host = 호스트 이름 또는 주소를 입력해 주세요.
# A host that ssh would read as an option.
environments-problem-host-dash = 호스트 이름은 하이픈으로 시작할 수 없어요.
# A bad port.
environments-problem-port = 포트는 1에서 65535 사이의 숫자예요.
# A user that ssh would read as an option.
environments-problem-user = 사용자 이름은 하이픈으로 시작할 수 없어요.
# Their note.
environments-secret-note = Ensemblr는 입력값을 ssh에 전달해요. 저장을 선택한 경우에만 보관하며, Ensemblr가 다른 기기로 직접 보내는 정보는 없어요.
# The remember switch.
environments-remember = 키체인에 저장
# The field's placeholder.
environments-secret-placeholder = 암호
# The passphrase's.
environments-passphrase-placeholder = 키 암호
# Submit.
environments-submit = 계속
# A new host's title.
environments-host-key-title = 이 기기를 신뢰할까요?
# What it says above ssh's text.
environments-host-key-body = 이 기기에 처음 연결해요. 표시된 지문이 기기의 지문과 일치하는지 확인해 주세요.
# Its button.
environments-host-key-ok = 연결
# Other questions.
environments-other-title = ssh 입력 요청
# Their field.
environments-other-placeholder = 응답
# The mismatch screen's title.
environments-mismatch-title = 버전이 일치하지 않아요
# Its action.
environments-mismatch-retry = 다시 확인
# The switcher's tooltip; its label is the Environment's name.
environments-switch-tip = 설정을 표시할 기기 선택
# A greyed switcher entry's tip.
environments-switch-offline = 연결 안 됨
# The Copy button's tooltip, beside the switcher.
environments-copy-tip = 이 설정을 다른 기기로 복사
# The tooltip of a control that picks a file or folder on this computer,
# off while Settings edits another.
environments-pick-elsewhere = 이 선택기에서는 현재 기기의 경로만 볼 수 있어요. 대상 기기의 경로를 직접 입력해 주세요.
# The Environments section of the sidebar.
environments-section = 환경
# A greyed row's line.
environments-cant-reach = 연결할 수 없음
# Its click.
environments-retry-now = 지금 다시 시도

## Sentences with names and counts.

# The row's Details disclosure, first part: the version, as in "Version 0.3.0 · 4 addresses · What ssh said". `$version` is the Environment's version.
environments-details-version = 버전 { $version }
# The row's Details disclosure, last part: a link to what ssh printed.
environments-details-said = ssh 출력
# How many network addresses a Machine has, as in "1 address", "4 addresses".
environments-addresses = 주소 { $count }개
# What the Remove dialog asks. `$name` is the Environment's name.
environments-remove-title = { $name } 기기를 제거할까요?
# The Duplicate state's chip. `$of` is the name of the Environment it repeats.
environments-state-duplicate = { $of }와(과) 같은 환경
# The line after a good connection: what answered. `$machine` is its name, `$version` Ensemblr's version there.
environments-connected-line = Ensemblr { $version } 버전이 실행 중인 { $machine } 기기에 연결됐어요.
# A password prompt's title. `$host` is the computer asking.
environments-password-title = { $host } 호스트 암호
# A passphrase prompt's title. `$file` is the key file.
environments-passphrase-title = { $file } 파일의 키 암호

## The version-mismatch message, naming the older side.

# The other computer runs the older Ensemblr. `$machine` is its name.
environments-mismatch-environment = { $machine } 기기의 Ensemblr 버전이 오래됐어요. 해당 기기에서 Ensemblr를 업데이트해 주세요.
# This app is the older side. `$machine` is the other computer's name.
environments-mismatch-app = 이 앱이 { $machine } 기기의 Ensemblr보다 오래됐어요. 이 앱을 업데이트해 주세요.
# The other side said nothing about its version. `$machine` is its name.
environments-mismatch-unknown = { $machine } 기기의 Ensemblr 버전이 달라요. 더 오래된 쪽을 업데이트해 주세요.

## What a failed dial says, in words; ssh's own text goes under it verbatim.

# The other computer's Ensemblr is older than this app. `$machine` is its name.
environments-dial-no-pipe = { $machine } 기기의 Ensemblr가 이 앱보다 오래됐어요. 해당 기기에서 Ensemblr를 업데이트해 주세요.
# The two sides are on different release channels. `$theirs` and `$ours` are channel names.
environments-dial-channel = { $machine } 기기의 Ensemblr는 { $theirs } 채널이고 이 앱은 { $ours } 채널이에요. 같은 채널끼리 연결할 수 있어요.
# ssh could not reach the computer. `$machine` is its name.
environments-dial-ssh = ssh로 { $machine } 기기에 연결하지 못했어요.
# Ensemblr would not start on the computer. `$machine` is its name.
environments-dial-pipe = { $machine } 기기에서 Ensemblr를 시작하지 못했어요.
# Nothing listens on the computer's socket. `$machine` is its name.
environments-dial-socket = { $machine } 기기에서 응답이 없어요.

## Settings' header and panes.

# In place of a pane while another Environment's settings are on their way. `$machine` is its name.
environments-reading = { $machine } 기기의 설정 읽는 중…
# In place of a pane while that Environment can't be reached. `$machine` is its name.
environments-unreachable = { $machine } 기기에 연결할 수 없어요. 연결되면 여기에 설정이 표시돼요.

## Fallbacks.

# The name of a Machine that has none yet.
environments-another-machine = 다른 기기
# The tooltip of the key file's clear button in the Add dialog.
environments-key-clear-tip = 기본 키 사용
