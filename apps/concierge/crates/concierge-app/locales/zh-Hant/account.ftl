## Settings > Accounts: this Machine's Accounts on Sync servers, signing in
## with a mailed code, Recovery keys, the Machines under each Account.

# Settings > Accounts, first screen: what an Account is for, shown while this Machine isn't signed in.
account-signed-out-line = 登入同步伺服器，即可在裝置之間同步專案、自動化和任務。未登入時，所有資料都只保留在此裝置。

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
account-server-missing = 輸入同步伺服器的位址。

# Error under the code field when it isn't six digits.
account-code-invalid = 驗證碼為六位數。

# Description of the "Sign in" section heading.
account-sign-in-line = 伺服器會將六位數驗證碼寄到此地址。如果這個地址還沒有帳號，系統就會建立一個。

# Description under the "Sync server" row label.
account-server-row-line = 你所執行的伺服器位址。

# Description under the "Email" row label.
account-email-row-line = 接收驗證碼的電子郵件地址。

# Description under the "Code" row label.
account-code-row-line = 輸入電子郵件中的六位數驗證碼。

# Description of the "Accounts" section heading.
account-accounts-line = 每個帳號都透過各自的同步伺服器同步。每個專案、任務、自動化和技能都會歸到其中一個帳號，或僅保留在此裝置。

# Description under the Alias row label (ADR 0100).
account-alias-row-line = 此處會顯示別名，取代電子郵件地址。

# Description under the Default Account row label.
account-default-account-line = 專案以外的新聊天和任務預設存放於此。

# Shown in an Account's card while the server lists no Machines.
account-no-machines = 尚無裝置。

# Line above the code field. `{ $email }` is the address the code went to; keep the backticks, they mark code.
account-code-sent-line = 驗證碼已寄到 `{ $email }`，十分鐘內有效。

# Line above the code field when signing in makes a new Account. `{ $server }` is the Sync server's address; keep the backticks.
account-new-account-line = 登入後會在 `{ $server }` 上建立新帳號。

# Note on the card of an Account this Machine was signed out of elsewhere.
account-signed-out-elsewhere-line = 此帳號的另一部裝置或同步伺服器管理員已將此裝置登出。任務和專案仍保留在此，重新登入後才會同步。

# Line under the address on the card of an Account this Machine was signed out of. `{ $host }` is the server's host name.
account-card-signed-out = { $host } · 已從別處登出

# Line under the address on a card: when this Machine last synced. `{ $when }` is a relative time such as "5 min ago".
account-last-synced = 上次同步：{ $when }

# Line under the address on a card: how many changes the server doesn't have yet.
account-unsent = { $count } 項變更尚未傳送

# Line under another Machine's name: when the server last heard from it. `{ $when }` is a relative time.
account-last-seen = 上次連線：{ $when }

# Line under another Machine's name when the server never heard from it.
account-not-seen-yet = 尚未連線

# Warning while the Sync server is silent after a failed sign-out.
account-stale-machines = 下方列出上次收到回應時的裝置。

# Shown while the Accounts pane has nothing to show because loading failed; the reason follows.
account-waiting-failed = 無法讀取此裝置的帳號

# Shown while the Accounts pane loads.
account-waiting-loading = 正在讀取此裝置的帳號…

# Label of the Sync server row.
account-sync-server = 同步伺服器

# Label of the email row.
account-email = 電子郵件

# Button that asks the server to mail a code, while the request runs.
account-sending = 正在傳送…

# Button that asks the server to mail a code.
account-send-code = 傳送驗證碼

# Cancel button of the sign-in steps.
account-cancel = 取消

# Heading of the section where the server and email are typed.
account-sign-in = 登入

# Label of the sign-in code row.
account-code = 驗證碼

# Label of the Recovery key row, in the sign-in step, on a locked Account's card, and on an Account's card.
account-recovery-key = 復原金鑰

# Sign-in button of the code step, while the request runs.
account-signing-in = 正在登入…

# Sign-in button of the code step.
account-sign-in-button = 登入

# Button of the code step that goes back to the server and email.
account-use-another-address = 改用其他地址

# Heading of the section where the mailed code is typed.
account-enter-code = 輸入驗證碼

# Button that tries a failed sign-out again.
account-try-again = 再試一次

# Button that signs this Machine out of an Account without telling the server; keep it short.
account-sign-out-here-only = 僅登出此裝置

# Title of the notice shown after a sign-out the server didn't hear.
account-still-signed-in = 此裝置仍處於登入狀態

# Button on an Account's card that signs this Machine out, while it runs.
account-signing-out = 正在登出…

# Button on an Account's card that signs this Machine out; a dialog follows.
account-sign-out-ellipsis = 登出…

# Button on an Account's card that shows or hides its Alias, Machines and key; keep it short.
account-details = 詳細資料

# Button on the card of an Account this Machine was signed out of elsewhere.
account-sign-in-again = 重新登入

# Button that removes an Account from this Machine, while it runs.
account-removing = 正在移除…

# Button that removes an Account from this Machine.
account-remove-from-machine = 從此裝置移除

# Button that removes an Account anyway, losing changes the server never got; a dialog follows.
account-remove-anyway = 仍要移除…

# Title of the notice on a signed-out card.
account-signed-out-elsewhere = 已從別處登出

# Title of the notice on a signed-out card that has unsent changes. `{ $unsent }` is the line saying how many changes weren't sent.
account-signed-out-elsewhere-unsent = 已從別處登出 · { $unsent }

# Button that opens the sign-in steps for another Account.
account-add-account = 新增帳號

# Heading of the section listing the Accounts.
account-accounts = 帳號

# Label of the Default Account row.
account-default-account = 預設帳號

# Shown in the Default Account picker while the choice is saved.
account-saving = 正在儲存…

# Tag on the row of the Machine the app runs on; keep it short.
account-this-machine = 此裝置

# Button that signs another Machine out of the Account.
account-sign-out-machine = 登出

# Label of the Alias row on an Account's card.
account-alias = 別名

# Button that unlocks an Account with its Recovery key, while it runs.
account-unlocking = 正在解鎖…

# Button that unlocks an Account with its Recovery key.
account-unlock = 解鎖

# Label of the row showing an Account's key fingerprint.
account-key-fingerprint = 金鑰指紋

# Button that makes a new Recovery key, while it runs.
account-making-new-key = 正在建立新金鑰…

# Button that makes a new Recovery key; a dialog asks first.
account-make-new-key = 建立新的復原金鑰…

# Tooltip of the button that copies the key fingerprint.
account-copy-fingerprint = 複製指紋

# Button that closes the screen showing a new Recovery key.
account-done = 完成

# Button that copies the Recovery key, after it was copied.
account-copied = 已複製

# Button that copies the Recovery key.
account-copy = 複製

# Title of the dialog that asks before signing another Machine out. `{ $name }` is the Machine's name.
account-confirm-sign-out-title = 要將 { $name } 登出嗎？

# Body of that dialog. `{ $name }` is the Machine's name.
account-confirm-sign-out-description = { $name } 將停止使用此帳號，下次登入需要新的驗證碼。

# Confirm button of that dialog.
account-confirm-sign-out-ok = 登出

# Body of the dialog that asks before a new Recovery key is made. `{ $email }` is the Account's address; `{ $note }` says that the old key stops working.
account-confirm-new-key-description = 適用於 { $email }。{ $note }

# Confirm button of that dialog.
account-confirm-new-key-ok = 建立新金鑰

# Title of the dialog that asks before removing an Account from this Machine. `{ $email }` is the Account's address.
account-confirm-remove-title = 要從此裝置移除 { $email } 嗎？

# Body of that dialog.
account-confirm-remove-description = 此帳號的任務、專案及尚未傳到同步伺服器的變更都會從此裝置移除。伺服器會保留已收到的資料。

# Confirm button of that dialog.
account-confirm-remove-ok = 移除

# Title of the dialog that asks before signing out of an Account on this Machine alone.
account-confirm-forget-title = 只登出此裝置嗎？

# Body of that dialog.
account-confirm-forget-description = 此帳號的任務和專案將從此裝置移除。由於無法通知同步伺服器，伺服器仍會列出此裝置，並拒絕下次登入，直到另一部裝置或伺服器管理員將此裝置登出。

# Confirm button of that dialog; keep it short.
account-confirm-forget-ok = 僅登出此裝置

# What the move dialog says when it can't count the Account's Skills, so it signs nothing out.
account-placement-unreadable = 無法讀取此帳號的技能，因此無法統計將從此裝置移除的資料。請關閉後再試一次。
