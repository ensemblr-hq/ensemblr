## The Fleet's words: the Settings section, "Add to My Fleet", Remove and what a Fleet route says when it fails.

fleet-section-title = 플릿

# The note under the Fleet section's title.
fleet-section-note = 플릿에 속한 기기들은 로그인 없이 서로의 환경에 연결하고 Linear, Kaneo, Infisical 계정과 시크릿을 공유해요. 각 기기는 자체 키를 보관해요.

# Heading of the card describing this computer.
fleet-this-title = 이 기기

# Status when this Machine is in no Fleet.
fleet-not-joined = 플릿에 속하지 않음

# Explains how to join a Fleet.
fleet-not-joined-body = SSH로 연결한 환경에서 '내 플릿에 추가'를 선택해 주세요. 두 기기에 각각 키가 생기고 서로의 주소를 받아요.

# Status when this Machine is in a Fleet.
fleet-in-fleet = 플릿에 속함

# This Machine's key fingerprint, with its label. $fingerprint is the fingerprint.
fleet-fingerprint = 지문 { $fingerprint }

# Heading of the listening choice.
fleet-listen-title = 연결 수신

# Listening choice: every network interface.
fleet-listen-all = 모든 인터페이스

# Listening choice: only chosen addresses.
fleet-listen-chosen = 선택한 주소

# Listening choice: not listening.
fleet-listen-off = 끔

# Explains the "Every interface" choice.
fleet-listen-all-note = 플릿의 모든 기기가 이 기기에 연결할 수 있어요. 이 기기가 연결된 모든 네트워크에서 연결을 받아요.

# Explains the "Chosen addresses" choice.
fleet-listen-chosen-note = 선택한 주소에서만 플릿 연결을 받아요.

# Explains the "Off" choice.
fleet-listen-off-note = 이 기기로 들어오는 연결은 받지 않아요. 이 기기에서 다른 기기로 연결할 수는 있어요.

# Warning when "Chosen addresses" has no address ticked.
fleet-listen-none-chosen = 선택한 주소가 없어요. 연결을 받으려면 주소를 하나 이상 선택해 주세요.

# Label before the addresses this Machine listens on.
fleet-listening-on = 연결을 받는 주소

# The disclosure that holds the port and the hostnames.
fleet-reach-title = 포트 및 호스트 이름

# Label of the port field.
fleet-port = 포트

# Error under the port field when the typed port is not a number from 1 to 65535.
fleet-port-problem = 포트는 1에서 65535 사이의 숫자예요.

# The port field while it is empty: the Channel picks one.
fleet-port-placeholder = 기본값

# Heading of the hostnames list.
fleet-hostnames-title = 호스트 이름

# Explains what hostnames are for.
fleet-hostnames-note = 주소가 바뀌면 다른 기기가 DNS 또는 tailnet의 이름으로 연결을 시도할 수 있어요.

# Example hostname in the empty hostname field; keep it as a plausible example name.
# Same as English.
fleet-hostname-placeholder = mac-studio.tailnet.ts.net

# Button that adds a typed hostname; keep it short.
fleet-hostname-add = 추가

# Tooltip of the button that removes a hostname.
fleet-hostname-remove-tip = 이 호스트 이름 제거

# Shown when no hostname was added.
fleet-hostnames-none = 추가된 호스트 이름이 없어요.

# Heading of the list of Machines in the Fleet.
fleet-members-title = 구성원

# Shown when the Fleet has no other Machine.
fleet-members-none = 아직 다른 기기가 없어요.

# Badge on the row that is this Machine; keep it short.
fleet-member-you = 이 기기

# A member's status: it answers.
fleet-member-reachable = 연결 가능

# A member's status: it doesn't answer.
fleet-member-unreachable = 연결 불가

# A member's status while it is being checked.
fleet-member-checking = 확인 중

# Which Machine added a member. $name is that Machine's name.
fleet-added-by = 추가한 기기 · { $name }

# A member's ⋯ button: its tooltip.
fleet-more = 추가 동작

# Button that adds an Environment's computer to My Fleet.
fleet-add-to-fleet = 내 플릿에 추가

# Note shown on a Mac before the first add.
fleet-add-mac-note = 처음에는 macOS에서 들어오는 연결을 허용할지 물어요. 다른 기기에서 이 기기에 연결할 수 있도록 허용해 주세요.

# Button label while adding; keep it short.
fleet-adding = 추가 중

# Tooltip of "Add to My Fleet".
fleet-add-tip = 두 기기가 플릿에 가입하고 서로의 연결 정보를 받아요.

# Headline when adding failed; a reason may follow.
fleet-add-failed = 플릿에 추가하지 못했어요.

# Toast after a Machine was removed.
fleet-removed-from-fleet = 플릿에서 제거됨

# A member's status, and the reason a route fails, when the Fleet no longer admits it.
fleet-not-admitted = 이 플릿에 더 이상 속하지 않음

# Toast when removing failed.
fleet-remove-failed = 플릿에서 제거하지 못했어요. 다시 시도해 주세요.

# Toast when saving a Fleet setting failed.
fleet-save-failed = 저장하지 못했어요. 다시 시도해 주세요.

# Cancel button of the Remove dialog.
fleet-cancel = 취소

# Confirm button of the Remove dialog.
fleet-remove-ok = 플릿에서 제거

# Menu item that adds to My Fleet.
fleet-menu-add = 내 플릿에 추가

# Menu item that opens the Remove dialog.
fleet-menu-remove = 플릿에서 제거…

# Menu item that opens the Fleet section of Settings.
fleet-menu-settings = 플릿…

# Route line of an entry reached through the Fleet.
fleet-route-fleet = 내 플릿을 통해 연결

# Route line of an entry with both routes. { $ssh } is the SSH route's text.
fleet-route-fleet-or-ssh = 내 플릿을 통해 연결 또는 { $ssh }

# Remove dialog title. { $name } is the Machine's name.
fleet-remove-title = { $name } 기기를 플릿에서 제거할까요?

# Remove dialog body. { $name } is the Machine's name.
fleet-remove-body = { $name } 기기가 다시 가입하기 전까지 이곳의 환경에 연결할 수 없어요.

# Remove dialog, after the body, when the Machine holds something shared. "It" is the Machine.
fleet-remove-forgets = 이 사실을 알게 되는 즉시 플릿에서 공유한 항목을 지워요.

# Remove dialog, last, when the Machine added others. { $added } is a comma-separated list of names.
fleet-remove-added = 이 기기가 추가한 { $added } 기기는 플릿 구성원으로 남아요.

# Why "Add to My Fleet" failed; this computer has no keyring that can keep the key. { $machine } is the Machine's name.
fleet-add-no-keyring-here = { $machine } 기기에 플릿 키를 저장할 키링이 없어요. 설정의 연동에서 { $choice } 옵션을 선택한 뒤 다시 추가해 주세요.

# Why "Add to My Fleet" failed on another computer. { $machine } is its name; keep the command as is.
fleet-add-no-keyring-there = { $machine } 기기에 플릿 키를 저장할 키링이 없어요. { $machine } 기기에서 `ensemblr secrets use-file-store`를 실행한 뒤 다시 추가해 주세요.

# The headline of a failed add, then the reason. { $reason } is a sentence.
fleet-add-failed-reason = 플릿에 추가하지 못했어요. { $reason }

# A Fleet route failed: this Machine is in no Fleet.
fleet-tunnel-not-joined = 이 기기는 아직 플릿에 속하지 않아요.

# A Fleet route failed: no address answered. { $name } is the Machine, { $tried } the addresses tried.
fleet-tunnel-unreachable = { $tried }에서 { $name } 기기의 응답을 받지 못했어요.

# A Fleet route failed: the other side runs another Fleet version. { $name } is the Machine, { $theirs } and { $ours } version numbers.
fleet-tunnel-version-theirs = { $name } 기기를 업데이트해 주세요. 해당 기기의 플릿 버전은 { $theirs }, 이쪽은 { $ours } 버전이에요.

# Same, when this Machine is the older one.
fleet-tunnel-version-ours = 이 기기를 업데이트해 주세요. 상대 기기의 플릿 버전은 { $theirs }, 이쪽은 { $ours } 버전이에요.

# A Fleet route failed: the other Machine took too long. { $name } is the Machine.
fleet-tunnel-timeout = { $name } 기기의 응답 시간이 초과됐어요.

# Remove dialog, the heading of what to do if the Machine is lost. { $name } is the Machine's name.
fleet-remove-lost = { $name } 기기를 잃어버렸다면

# Under that heading. "It" is the Machine; the steps are the rows below.
fleet-remove-lost-line = 사본이 남아요. 아래 단계로 사본을 쓸 수 없게 하세요.

# The step for every Linear account, beside their names.
fleet-remove-lost-linear = 연결을 해제한 뒤 다시 연결하세요.

# The step for every Kaneo account.
fleet-remove-lost-kaneo = Kaneo에서 API 키를 교체하거나 세션을 종료하세요.

# The step for every Infisical Machine Identity.
fleet-remove-lost-infisical = Infisical에서 클라이언트 시크릿을 교체하세요.

# The shared Secret rows, counted: a row's name, its step under it.
fleet-remove-lost-rows = { $count ->
       *[other] 공유 시크릿 { $count }개
    }

# The step for the { $count } shared Secret rows.
fleet-remove-lost-rows-step = { $count ->
       *[other] 발급한 곳에서 값을 교체하세요.
    }

fleet-shared-notice = 이제 플릿에서 Linear, Kaneo, Infisical 계정과 시크릿을 공유해요. 기기마다 값이 달랐던 항목은 각 기기에 남고 ‘이 기기에만’으로 표시돼요.
