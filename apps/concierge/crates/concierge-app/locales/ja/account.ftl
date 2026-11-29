## Settings > Accounts: this Machine's Accounts on Sync servers, signing in
## with a mailed code, Recovery keys, the Machines under each Account.

# Settings > Accounts, first screen: what an Account is for, shown while this Machine isn't signed in.
account-signed-out-line = 同期サーバーにサインインすると、このマシンのプロジェクト、オートメーション、タスクを、ほかのマシンと同期できます。サインインしない場合、すべてこのマシンに保存されます。

# Placeholder of the Sync server's address field.
# Same as English.
account-server-placeholder = https://sync.example.com

# Placeholder of the email field.
# Same as English.
account-email-placeholder = you@example.com

# Placeholder of the sign-in code field (six digits).
account-code-placeholder = 123456

# Error under the Sync server field when it is empty.
account-server-missing = 同期サーバーのアドレスを入力してください。

# Error under the code field when it isn't six digits.
account-code-invalid = コードは 6 桁です。

# Description of the "Sign in" section heading.
account-sign-in-line = サーバーが 6 桁のコードをこのアドレスにメールで送ります。アカウントのないアドレスには、新しいアカウントが作られます。

# Description under the "Sync server" row label.
account-server-row-line = 運用しているサーバーのアドレスです。

# Description under the "Email" row label.
account-email-row-line = サーバーがコードを送るメールアドレスです。

# Description under the "Code" row label.
account-code-row-line = メールに記載された 6 桁の数字です。

# Description of the "Accounts" section heading.
account-accounts-line = 各アカウントは、それぞれの同期サーバーを通して同期します。プロジェクト、タスク、オートメーション、スキルはすべて、いずれかのアカウントに属するか、このマシンだけに保存されます。

# Description under the Alias row label (ADR 0100).
account-alias-row-line = ここでは、メールアドレスの代わりに表示されます。

# Description under the Default Account row label.
account-default-account-line = プロジェクト外の新しいチャットやタスクを始めるアカウントです。

# Shown in an Account's card while the server lists no Machines.
account-no-machines = マシンはまだ一覧にありません。

# Line above the code field. `{ $email }` is the address the code went to; keep the backticks, they mark code.
account-code-sent-line = `{ $email }` にコードを送信しました。有効期間は 10 分です。

# Line above the code field when signing in makes a new Account. `{ $server }` is the Sync server's address; keep the backticks.
account-new-account-line = サインインすると、`{ $server }` に新しいアカウントが作られます。

# Note on the card of an Account this Machine was signed out of elsewhere.
account-signed-out-elsewhere-line = アカウントのほかのマシン、または同期サーバーの管理者が、このマシンをサインアウトしました。タスクとプロジェクトはここに残りますが、再びサインインするまで同期されません。

# Line under the address on the card of an Account this Machine was signed out of. `{ $host }` is the server's host name.
account-card-signed-out = { $host } · 別の場所でサインアウト済み

# Line under the address on a card: when this Machine last synced. `{ $when }` is a relative time such as "5 min ago".
account-last-synced = 最終同期：{ $when }

# Line under the address on a card: how many changes the server doesn't have yet.
account-unsent = { $count ->
   *[other] 未送信の変更が{ $count }件あります
}

# Line under another Machine's name: when the server last heard from it. `{ $when }` is a relative time.
account-last-seen = 最終確認：{ $when }

# Line under another Machine's name when the server never heard from it.
account-not-seen-yet = まだ確認されていません

# Warning while the Sync server is silent after a failed sign-out.
account-stale-machines = 以下のマシンは、サーバーが最後に応答したときの情報です。

# Shown while the Accounts pane has nothing to show because loading failed; the reason follows.
account-waiting-failed = このマシンのアカウントを読み込めませんでした

# Shown while the Accounts pane loads.
account-waiting-loading = このマシンのアカウントを読み込み中…

# Label of the Sync server row.
account-sync-server = 同期サーバー

# Label of the email row.
account-email = メール

# Button that asks the server to mail a code, while the request runs.
account-sending = 送信中…

# Button that asks the server to mail a code.
account-send-code = コードを送信

# Cancel button of the sign-in steps.
account-cancel = キャンセル

# Heading of the section where the server and email are typed.
account-sign-in = サインイン

# Label of the sign-in code row.
account-code = コード

# Label of the Recovery key row, in the sign-in step, on a locked Account's card, and on an Account's card.
account-recovery-key = 復旧キー

# Sign-in button of the code step, while the request runs.
account-signing-in = サインイン中…

# Sign-in button of the code step.
account-sign-in-button = サインイン

# Button of the code step that goes back to the server and email.
account-use-another-address = 別のアドレスを使用

# Heading of the section where the mailed code is typed.
account-enter-code = コードを入力

# Button that tries a failed sign-out again.
account-try-again = 再試行

# Button that signs this Machine out of an Account without telling the server; keep it short.
account-sign-out-here-only = このマシンだけサインアウト

# Title of the notice shown after a sign-out the server didn't hear.
account-still-signed-in = このマシンではまだサインインしたままです

# Button on an Account's card that signs this Machine out, while it runs.
account-signing-out = サインアウト中…

# Button on an Account's card that signs this Machine out; a dialog follows.
account-sign-out-ellipsis = サインアウト…

# Button on an Account's card that shows or hides its Alias, Machines and key; keep it short.
account-details = 詳細

# Button on the card of an Account this Machine was signed out of elsewhere.
account-sign-in-again = 再度サインイン

# Button that removes an Account from this Machine, while it runs.
account-removing = 削除中…

# Button that removes an Account from this Machine.
account-remove-from-machine = このマシンから削除

# Button that removes an Account anyway, losing changes the server never got; a dialog follows.
account-remove-anyway = このまま削除…

# Title of the notice on a signed-out card.
account-signed-out-elsewhere = 別の場所でサインアウト済み

# Title of the notice on a signed-out card that has unsent changes. `{ $unsent }` is the line saying how many changes weren't sent.
account-signed-out-elsewhere-unsent = 別の場所でサインアウト済み · { $unsent }

# Button that opens the sign-in steps for another Account.
account-add-account = アカウントを追加

# Heading of the section listing the Accounts.
account-accounts = アカウント

# Label of the Default Account row.
account-default-account = デフォルトのアカウント

# Shown in the Default Account picker while the choice is saved.
account-saving = 保存中…

# Tag on the row of the Machine the app runs on; keep it short.
account-this-machine = このマシン

# Button that signs another Machine out of the Account.
account-sign-out-machine = サインアウト

# Label of the Alias row on an Account's card.
account-alias = エイリアス

# Button that unlocks an Account with its Recovery key, while it runs.
account-unlocking = ロック解除中…

# Button that unlocks an Account with its Recovery key.
account-unlock = ロック解除

# Label of the row showing an Account's key fingerprint.
account-key-fingerprint = キーのフィンガープリント

# Button that makes a new Recovery key, while it runs.
account-making-new-key = 新しいキーを作成中…

# Button that makes a new Recovery key; a dialog asks first.
account-make-new-key = 新しい復旧キーを作成…

# Tooltip of the button that copies the key fingerprint.
account-copy-fingerprint = フィンガープリントをコピー

# Button that closes the screen showing a new Recovery key.
account-done = 完了

# Button that copies the Recovery key, after it was copied.
account-copied = コピーしました

# Button that copies the Recovery key.
account-copy = コピー

# Title of the dialog that asks before signing another Machine out. `{ $name }` is the Machine's name.
account-confirm-sign-out-title = { $name } をサインアウトしますか？

# Body of that dialog. `{ $name }` is the Machine's name.
account-confirm-sign-out-description = { $name } はこのアカウントを使えなくなり、再びサインインするには新しいコードが必要です。

# Confirm button of that dialog.
account-confirm-sign-out-ok = サインアウト

# Body of the dialog that asks before a new Recovery key is made. `{ $email }` is the Account's address; `{ $note }` says that the old key stops working.
account-confirm-new-key-description = 対象：{ $email }。{ $note }

# Confirm button of that dialog.
account-confirm-new-key-ok = 新しいキーを作成

# Title of the dialog that asks before removing an Account from this Machine. `{ $email }` is the Account's address.
account-confirm-remove-title = { $email } をこのマシンから削除しますか？

# Body of that dialog.
account-confirm-remove-description = このアカウントのタスクとプロジェクトは、このマシンから削除されます。同期サーバーに届いていない変更も失われます。サーバーにすでにあるデータは残ります。

# Confirm button of that dialog.
account-confirm-remove-ok = 削除

# Title of the dialog that asks before signing out of an Account on this Machine alone.
account-confirm-forget-title = このマシンだけサインアウトしますか？

# Body of that dialog.
account-confirm-forget-description = このアカウントのタスクとプロジェクトは、このマシンから削除されます。同期サーバーには通知できなかったため、サーバーにはこのマシンが残ったままです。ほかのマシンまたはサーバーの管理者がサインアウトさせるまで、このマシンの次回のサインインは拒否されます。

# Confirm button of that dialog; keep it short.
account-confirm-forget-ok = このマシンだけサインアウト

# What the move dialog says when it can't count the Account's Skills, so it signs nothing out.
account-placement-unreadable = このアカウントのスキルを読み込めないため、このマシンから削除される項目の数を確認できません。いったん閉じて、もう一度お試しください。
