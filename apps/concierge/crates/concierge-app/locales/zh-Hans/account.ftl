## Settings > Accounts: this Machine's Accounts on Sync servers, signing in
## with a mailed code, Recovery keys, the Machines under each Account.

# Settings > Accounts, first screen: what an Account is for, shown while this Machine isn't signed in.
account-signed-out-line = 登录同步服务器，将这台计算机上的项目、自动化和任务与其他计算机同步。未登录时，所有内容都保存在本机。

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
account-server-missing = 请输入同步服务器地址。

# Error under the code field when it isn't six digits.
account-code-invalid = 验证码为六位数字。

# Description of the "Sign in" section heading.
account-sign-in-line = 服务器会向该邮箱发送六位验证码。如果该邮箱没有账户，将创建新账户。

# Description under the "Sync server" row label.
account-server-row-line = 你运行的服务器地址。

# Description under the "Email" row label.
account-email-row-line = 用于接收验证码的邮箱。

# Description under the "Code" row label.
account-code-row-line = 邮件中的六位数字。

# Description of the "Accounts" section heading.
account-accounts-line = 每个账户通过自己的同步服务器同步。项目、任务、自动化和技能都归属某个账户，或仅保存在此计算机上。

# Description under the Alias row label (ADR 0100).
account-alias-row-line = 在此处代替邮箱地址显示。

# Description under the Default Account row label.
account-default-account-line = 在项目外新建聊天和任务时使用此账户。

# Shown in an Account's card while the server lists no Machines.
account-no-machines = 暂无计算机。

# Line above the code field. `{ $email }` is the address the code went to; keep the backticks, they mark code.
account-code-sent-line = 验证码已发送到 `{ $email }`，十分钟内有效。

# Line above the code field when signing in makes a new Account. `{ $server }` is the Sync server's address; keep the backticks.
account-new-account-line = 登录将在 `{ $server }` 上创建新账户。

# Note on the card of an Account this Machine was signed out of elsewhere.
account-signed-out-elsewhere-line = 此账户的另一台计算机或同步服务器管理员已让本机退出登录。任务和项目仍保存在本机，重新登录后才会继续同步。

# Line under the address on the card of an Account this Machine was signed out of. `{ $host }` is the server's host name.
account-card-signed-out = { $host } · 已在别处退出登录

# Line under the address on a card: when this Machine last synced. `{ $when }` is a relative time such as "5 min ago".
account-last-synced = 上次同步：{ $when }

# Line under the address on a card: how many changes the server doesn't have yet.
account-unsent = 还有 { $count } 项变更未发送

# Line under another Machine's name: when the server last heard from it. `{ $when }` is a relative time.
account-last-seen = 最近在线：{ $when }

# Line under another Machine's name when the server never heard from it.
account-not-seen-yet = 尚未上线

# Warning while the Sync server is silent after a failed sign-out.
account-stale-machines = 下方显示的是服务器上次响应时的计算机列表。

# Shown while the Accounts pane has nothing to show because loading failed; the reason follows.
account-waiting-failed = 无法读取本机账户

# Shown while the Accounts pane loads.
account-waiting-loading = 正在读取本机账户…

# Label of the Sync server row.
account-sync-server = 同步服务器

# Label of the email row.
account-email = 邮箱

# Button that asks the server to mail a code, while the request runs.
account-sending = 正在发送…

# Button that asks the server to mail a code.
account-send-code = 发送验证码

# Cancel button of the sign-in steps.
account-cancel = 取消

# Heading of the section where the server and email are typed.
account-sign-in = 登录

# Label of the sign-in code row.
account-code = 验证码

# Label of the Recovery key row, in the sign-in step, on a locked Account's card, and on an Account's card.
account-recovery-key = 恢复密钥

# Sign-in button of the code step, while the request runs.
account-signing-in = 正在登录…

# Sign-in button of the code step.
account-sign-in-button = 登录

# Button of the code step that goes back to the server and email.
account-use-another-address = 使用其他邮箱

# Heading of the section where the mailed code is typed.
account-enter-code = 输入验证码

# Button that tries a failed sign-out again.
account-try-again = 重试

# Button that signs this Machine out of an Account without telling the server; keep it short.
account-sign-out-here-only = 仅在此计算机上退出登录

# Title of the notice shown after a sign-out the server didn't hear.
account-still-signed-in = 你仍在此计算机上登录

# Button on an Account's card that signs this Machine out, while it runs.
account-signing-out = 正在退出登录…

# Button on an Account's card that signs this Machine out; a dialog follows.
account-sign-out-ellipsis = 退出登录…

# Button on an Account's card that shows or hides its Alias, Machines and key; keep it short.
account-details = 详情

# Button on the card of an Account this Machine was signed out of elsewhere.
account-sign-in-again = 重新登录

# Button that removes an Account from this Machine, while it runs.
account-removing = 正在移除…

# Button that removes an Account from this Machine.
account-remove-from-machine = 从此计算机移除

# Button that removes an Account anyway, losing changes the server never got; a dialog follows.
account-remove-anyway = 仍要移除…

# Title of the notice on a signed-out card.
account-signed-out-elsewhere = 已在别处退出登录

# Title of the notice on a signed-out card that has unsent changes. `{ $unsent }` is the line saying how many changes weren't sent.
account-signed-out-elsewhere-unsent = 已在别处退出登录 · { $unsent }

# Button that opens the sign-in steps for another Account.
account-add-account = 添加账户

# Heading of the section listing the Accounts.
account-accounts = 账户

# Label of the Default Account row.
account-default-account = 默认账户

# Shown in the Default Account picker while the choice is saved.
account-saving = 正在保存…

# Tag on the row of the Machine the app runs on; keep it short.
account-this-machine = 此计算机

# Button that signs another Machine out of the Account.
account-sign-out-machine = 退出登录

# Label of the Alias row on an Account's card.
account-alias = 别名

# Button that unlocks an Account with its Recovery key, while it runs.
account-unlocking = 正在解锁…

# Button that unlocks an Account with its Recovery key.
account-unlock = 解锁

# Label of the row showing an Account's key fingerprint.
account-key-fingerprint = 密钥指纹

# Button that makes a new Recovery key, while it runs.
account-making-new-key = 正在生成新密钥…

# Button that makes a new Recovery key; a dialog asks first.
account-make-new-key = 生成新的恢复密钥…

# Tooltip of the button that copies the key fingerprint.
account-copy-fingerprint = 复制指纹

# Button that closes the screen showing a new Recovery key.
account-done = 完成

# Button that copies the Recovery key, after it was copied.
account-copied = 已复制

# Button that copies the Recovery key.
account-copy = 复制

# Title of the dialog that asks before signing another Machine out. `{ $name }` is the Machine's name.
account-confirm-sign-out-title = 要让 { $name } 退出登录吗？

# Body of that dialog. `{ $name }` is the Machine's name.
account-confirm-sign-out-description = { $name } 将停止使用此账户，再次登录时需要新的验证码。

# Confirm button of that dialog.
account-confirm-sign-out-ok = 退出登录

# Body of the dialog that asks before a new Recovery key is made. `{ $email }` is the Account's address; `{ $note }` says that the old key stops working.
account-confirm-new-key-description = 此操作适用于 { $email }。{ $note }

# Confirm button of that dialog.
account-confirm-new-key-ok = 生成新密钥

# Title of the dialog that asks before removing an Account from this Machine. `{ $email }` is the Account's address.
account-confirm-remove-title = 要从此计算机移除 { $email } 吗？

# Body of that dialog.
account-confirm-remove-description = 该账户的任务、项目和未同步的变更将从本机移除。服务器会保留已收到的数据。

# Confirm button of that dialog.
account-confirm-remove-ok = 移除

# Title of the dialog that asks before signing out of an Account on this Machine alone.
account-confirm-forget-title = 要仅在此计算机上退出登录吗？

# Body of that dialog.
account-confirm-forget-description = 此账户的任务和项目将从本机移除。由于无法通知同步服务器，服务器仍会列出本机。在另一台计算机或服务器管理员让本机退出登录前，服务器会拒绝本机再次登录。

# Confirm button of that dialog; keep it short.
account-confirm-forget-ok = 仅在此计算机上退出登录

# What the move dialog says when it can't count the Account's Skills, so it signs nothing out.
account-placement-unreadable = 无法读取此账户的技能，因此无法统计将从此计算机移除的内容。请关闭此窗口后重试。
