## Settings > Accounts: this Machine's Accounts on Sync servers, signing in
## with a mailed code, Recovery keys, the Machines under each Account.

# Settings > Accounts, first screen: what an Account is for, shown while this Machine isn't signed in.
account-signed-out-line = 동기화 서버에 로그인하면 이 기기의 프로젝트, 자동화, 작업을 다른 기기와 동기화할 수 있어요. 로그인하지 않으면 모든 데이터가 이 기기에만 남아요.

# Placeholder of the Sync server's address field.
# Same as English.
account-server-placeholder = https://sync.example.com

# Placeholder of the email field.
# Same as English.
account-email-placeholder = you@example.com

# Placeholder of the sign-in code field (six digits).
# Same as English.
account-code-placeholder = 123456

# Error under the Sync server field when it is empty.
account-server-missing = 동기화 서버 주소를 입력하세요.

# Error under the code field when it isn't six digits.
account-code-invalid = 코드는 숫자 6자리예요.

# Description of the "Sign in" section heading.
account-sign-in-line = 서버에서 입력한 주소로 6자리 코드를 보내요. 해당 주소에 계정이 없으면 새로 만들어요.

# Description under the "Sync server" row label.
account-server-row-line = 직접 운영하는 서버의 주소예요.

# Description under the "Email" row label.
account-email-row-line = 서버에서 코드를 보낼 이메일 주소예요.

# Description under the "Code" row label.
account-code-row-line = 이메일로 받은 6자리 코드예요.

# Description of the "Accounts" section heading.
account-accounts-line = 각 계정은 해당 동기화 서버를 통해 동기화돼요. 프로젝트, 작업, 자동화, 스킬은 각각 계정에 속하거나 이 기기에서만 사용해요.

# Description under the Alias row label (ADR 0100).
account-alias-row-line = 여기에서 이메일 주소 대신 표시돼요.

# Description under the Default Account row label.
account-default-account-line = 새 채팅과 프로젝트에 속하지 않은 작업이 시작되는 계정이에요.

# Shown in an Account's card while the server lists no Machines.
account-no-machines = 아직 표시할 기기가 없어요.

# Line above the code field. `{ $email }` is the address the code went to; keep the backticks, they mark code.
account-code-sent-line = `{ $email }` 주소로 코드를 보냈어요. 10분 동안 사용할 수 있어요.

# Line above the code field when signing in makes a new Account. `{ $server }` is the Sync server's address; keep the backticks.
account-new-account-line = 로그인하면 `{ $server }`에 계정이 만들어져요.

# Note on the card of an Account this Machine was signed out of elsewhere.
account-signed-out-elsewhere-line = 계정의 다른 기기 또는 동기화 서버 운영자가 이 기기를 로그아웃시켰어요. 작업과 프로젝트는 기기에 남아 있으며 다시 로그인할 때까지 동기화되지 않아요.

# Line under the address on the card of an Account this Machine was signed out of. `{ $host }` is the server's host name.
account-card-signed-out = { $host } · 다른 곳에서 로그아웃됨

# Line under the address on a card: when this Machine last synced. `{ $when }` is a relative time such as "5 min ago".
account-last-synced = 마지막 동기화 { $when }

# Line under the address on a card: how many changes the server doesn't have yet.
account-unsent = 아직 보내지 않은 변경 사항 { $count }개

# Line under another Machine's name: when the server last heard from it. `{ $when }` is a relative time.
account-last-seen = 마지막 접속 { $when }

# Line under another Machine's name when the server never heard from it.
account-not-seen-yet = 아직 접속 기록 없음

# Warning while the Sync server is silent after a failed sign-out.
account-stale-machines = 아래 목록은 서버가 마지막으로 응답했을 때의 기기 목록이에요.

# Shown while the Accounts pane has nothing to show because loading failed; the reason follows.
account-waiting-failed = 이 기기의 계정을 읽지 못했어요

# Shown while the Accounts pane loads.
account-waiting-loading = 이 기기의 계정을 읽는 중…

# Label of the Sync server row.
account-sync-server = 동기화 서버

# Label of the email row.
account-email = 이메일

# Button that asks the server to mail a code, while the request runs.
account-sending = 보내는 중…

# Button that asks the server to mail a code.
account-send-code = 코드 보내기

# Cancel button of the sign-in steps.
account-cancel = 취소

# Heading of the section where the server and email are typed.
account-sign-in = 로그인

# Label of the sign-in code row.
account-code = 코드

# Label of the Recovery key row, in the sign-in step, on a locked Account's card, and on an Account's card.
account-recovery-key = 복구 키

# Sign-in button of the code step, while the request runs.
account-signing-in = 로그인 중…

# Sign-in button of the code step.
account-sign-in-button = 로그인

# Button of the code step that goes back to the server and email.
account-use-another-address = 다른 주소 사용

# Heading of the section where the mailed code is typed.
account-enter-code = 코드 입력

# Button that tries a failed sign-out again.
account-try-again = 다시 시도

# Button that signs this Machine out of an Account without telling the server; keep it short.
account-sign-out-here-only = 이 기기에서만 로그아웃

# Title of the notice shown after a sign-out the server didn't hear.
account-still-signed-in = 이 기기에는 여전히 로그인되어 있어요

# Button on an Account's card that signs this Machine out, while it runs.
account-signing-out = 로그아웃 중…

# Button on an Account's card that signs this Machine out; a dialog follows.
account-sign-out-ellipsis = 로그아웃…

# Button on an Account's card that shows or hides its Alias, Machines and key; keep it short.
account-details = 상세 정보

# Button on the card of an Account this Machine was signed out of elsewhere.
account-sign-in-again = 다시 로그인

# Button that removes an Account from this Machine, while it runs.
account-removing = 제거 중…

# Button that removes an Account from this Machine.
account-remove-from-machine = 이 기기에서 제거

# Button that removes an Account anyway, losing changes the server never got; a dialog follows.
account-remove-anyway = 그래도 제거…

# Title of the notice on a signed-out card.
account-signed-out-elsewhere = 다른 곳에서 로그아웃됨

# Title of the notice on a signed-out card that has unsent changes. `{ $unsent }` is the line saying how many changes weren't sent.
account-signed-out-elsewhere-unsent = 다른 곳에서 로그아웃됨 · { $unsent }

# Button that opens the sign-in steps for another Account.
account-add-account = 계정 추가

# Heading of the section listing the Accounts.
account-accounts = 계정

# Label of the Default Account row.
account-default-account = 기본 계정

# Shown in the Default Account picker while the choice is saved.
account-saving = 저장 중…

# Tag on the row of the Machine the app runs on; keep it short.
account-this-machine = 이 기기

# Button that signs another Machine out of the Account.
account-sign-out-machine = 로그아웃

# Label of the Alias row on an Account's card.
account-alias = 별칭

# Button that unlocks an Account with its Recovery key, while it runs.
account-unlocking = 잠금 해제 중…

# Button that unlocks an Account with its Recovery key.
account-unlock = 잠금 해제

# Label of the row showing an Account's key fingerprint.
account-key-fingerprint = 키 지문

# Button that makes a new Recovery key, while it runs.
account-making-new-key = 새 키 생성 중…

# Button that makes a new Recovery key; a dialog asks first.
account-make-new-key = 새 복구 키 만들기…

# Tooltip of the button that copies the key fingerprint.
account-copy-fingerprint = 지문 복사

# Button that closes the screen showing a new Recovery key.
account-done = 완료

# Button that copies the Recovery key, after it was copied.
account-copied = 복사됨

# Button that copies the Recovery key.
account-copy = 복사

# Title of the dialog that asks before signing another Machine out. `{ $name }` is the Machine's name.
account-confirm-sign-out-title = '{ $name }' 기기를 로그아웃할까요?

# Body of that dialog. `{ $name }` is the Machine's name.
account-confirm-sign-out-description = '{ $name }' 기기는 이 계정 사용을 중단해요. 다시 로그인하려면 새 코드가 필요해요.

# Confirm button of that dialog.
account-confirm-sign-out-ok = 로그아웃

# Body of the dialog that asks before a new Recovery key is made. `{ $email }` is the Account's address; `{ $note }` says that the old key stops working.
account-confirm-new-key-description = { $email } 계정에 적용돼요. { $note }

# Confirm button of that dialog.
account-confirm-new-key-ok = 새 키 만들기

# Title of the dialog that asks before removing an Account from this Machine. `{ $email }` is the Account's address.
account-confirm-remove-title = 이 기기에서 { $email } 계정을 제거할까요?

# Body of that dialog.
account-confirm-remove-description = 이 계정의 작업과 프로젝트, 동기화 서버에 아직 보내지 못한 변경 사항이 이 기기에서 삭제돼요. 서버에 이미 동기화된 데이터는 남아요.

# Confirm button of that dialog.
account-confirm-remove-ok = 제거

# Title of the dialog that asks before signing out of an Account on this Machine alone.
account-confirm-forget-title = 이 기기에서만 로그아웃할까요?

# Body of that dialog.
account-confirm-forget-description = 이 계정의 작업과 프로젝트가 이 기기에서 삭제돼요. 동기화 서버에 알리지 못했기 때문에 서버에는 이 기기가 계속 표시돼요. 다른 기기나 서버 운영자가 이 기기를 로그아웃해야 다시 로그인할 수 있어요.

# Confirm button of that dialog; keep it short.
account-confirm-forget-ok = 이 기기에서만 로그아웃

# What the move dialog says when it can't count the Account's Skills, so it signs nothing out.
account-placement-unreadable = 이 계정의 스킬을 읽지 못해 이 기기에서 제거할 항목을 셀 수 없어요. 이 창을 닫고 다시 시도하세요.
