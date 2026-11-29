## Settings > Accounts: this Machine's Accounts on Sync servers, signing in
## with a mailed code, Recovery keys, the Machines under each Account.

# Settings > Accounts, first screen: what an Account is for, shown while this Machine isn't signed in.
account-signed-out-line = Войдите на сервер синхронизации, чтобы проекты, автоматизации и задачи этой системы синхронизировались с другими вашими системами. Без входа всё остаётся только на этой системе.

# Placeholder of the Sync server's address field.
# Same as English.
account-server-placeholder = https://sync.example.com

# Placeholder of the email field.
# Same as English.
account-email-placeholder = you@example.com

# Placeholder of the sign-in code field (six digits).
account-code-placeholder = 123456

# Error under the Sync server field when it is empty.
account-server-missing = Введите адрес сервера синхронизации.

# Error under the code field when it isn't six digits.
account-code-invalid = Код состоит из шести цифр.

# Description of the "Sign in" section heading.
account-sign-in-line = Сервер отправит шестизначный код на этот адрес. Если у адреса нет аккаунта, будет создан новый.

# Description under the "Sync server" row label.
account-server-row-line = Адрес вашего сервера.

# Description under the "Email" row label.
account-email-row-line = Куда сервер отправит код.

# Description under the "Code" row label.
account-code-row-line = Шесть цифр из письма.

# Description of the "Accounts" section heading.
account-accounts-line = Каждый аккаунт синхронизируется через свой сервер синхронизации. Каждый проект, задача, автоматизация и навык хранятся в одном из них или только на этой системе.

# Description under the Alias row label (ADR 0100).
account-alias-row-line = Показывается здесь вместо адреса почты.

# Description under the Default Account row label.
account-default-account-line = Где начинаются новые чаты и задачи вне проекта.

# Shown in an Account's card while the server lists no Machines.
account-no-machines = Систем пока нет в списке.

# Line above the code field. `{ $email }` is the address the code went to; keep the backticks, they mark code.
account-code-sent-line = Мы отправили код на `{ $email }`. Он действует десять минут.

# Line above the code field when signing in makes a new Account. `{ $server }` is the Sync server's address; keep the backticks.
account-new-account-line = При входе будет создан новый аккаунт на `{ $server }`.

# Note on the card of an Account this Machine was signed out of elsewhere.
account-signed-out-elsewhere-line = Сеанс на этой системе завершён с другой системы аккаунта или оператором сервера синхронизации. Задачи и проекты остались здесь. Чтобы возобновить синхронизацию, войдите снова.

# Line under the address on the card of an Account this Machine was signed out of. `{ $host }` is the server's host name.
account-card-signed-out = { $host } · Вход завершён в другом месте

# Line under the address on a card: when this Machine last synced. `{ $when }` is a relative time such as "5 min ago".
account-last-synced = Последняя синхронизация: { $when }

# Line under the address on a card: how many changes the server doesn't have yet.
account-unsent = { $count ->
    [one] { $count } изменение ещё не отправлено
    [few] { $count } изменения ещё не отправлены
    [many] { $count } изменений ещё не отправлено
   *[other] { $count } изменения ещё не отправлено
}

# Line under another Machine's name: when the server last heard from it. `{ $when }` is a relative time.
account-last-seen = Последняя активность: { $when }

# Line under another Machine's name when the server never heard from it.
account-not-seen-yet = Активности пока не было

# Warning while the Sync server is silent after a failed sign-out.
account-stale-machines = Системы ниже взяты из последнего ответа сервера.

# Shown while the Accounts pane has nothing to show because loading failed; the reason follows.
account-waiting-failed = Не удалось прочитать аккаунты этой системы

# Shown while the Accounts pane loads.
account-waiting-loading = Читаю аккаунты этой системы…

# Label of the Sync server row.
account-sync-server = Сервер синхронизации

# Label of the email row.
account-email = Электронная почта

# Button that asks the server to mail a code, while the request runs.
account-sending = Отправка…

# Button that asks the server to mail a code.
account-send-code = Отправить код

# Cancel button of the sign-in steps.
account-cancel = Отмена

# Heading of the section where the server and email are typed.
account-sign-in = Вход

# Label of the sign-in code row.
account-code = Код

# Label of the Recovery key row, in the sign-in step, on a locked Account's card, and on an Account's card.
account-recovery-key = Ключ восстановления

# Sign-in button of the code step, while the request runs.
account-signing-in = Вход…

# Sign-in button of the code step.
account-sign-in-button = Войти

# Button of the code step that goes back to the server and email.
account-use-another-address = Другой адрес

# Heading of the section where the mailed code is typed.
account-enter-code = Введите код

# Button that tries a failed sign-out again.
account-try-again = Повторить

# Button that signs this Machine out of an Account without telling the server; keep it short.
account-sign-out-here-only = Выйти только здесь

# Title of the notice shown after a sign-out the server didn't hear.
account-still-signed-in = Вход на этой системе всё ещё действует

# Button on an Account's card that signs this Machine out, while it runs.
account-signing-out = Выход…

# Button on an Account's card that signs this Machine out; a dialog follows.
account-sign-out-ellipsis = Выйти…

# Button on an Account's card that shows or hides its Alias, Machines and key; keep it short.
account-details = Подробности

# Button on the card of an Account this Machine was signed out of elsewhere.
account-sign-in-again = Войти снова

# Button that removes an Account from this Machine, while it runs.
account-removing = Удаление…

# Button that removes an Account from this Machine.
account-remove-from-machine = Удалить с этой системы

# Button that removes an Account anyway, losing changes the server never got; a dialog follows.
account-remove-anyway = Всё равно удалить…

# Title of the notice on a signed-out card.
account-signed-out-elsewhere = Вход завершён в другом месте

# Title of the notice on a signed-out card that has unsent changes. `{ $unsent }` is the line saying how many changes weren't sent.
account-signed-out-elsewhere-unsent = Вход завершён в другом месте · { $unsent }

# Button that opens the sign-in steps for another Account.
account-add-account = Добавить аккаунт

# Heading of the section listing the Accounts.
account-accounts = Аккаунты

# Label of the Default Account row.
account-default-account = Аккаунт по умолчанию

# Shown in the Default Account picker while the choice is saved.
account-saving = Сохранение…

# Tag on the row of the Machine the app runs on; keep it short.
account-this-machine = Эта система

# Button that signs another Machine out of the Account.
account-sign-out-machine = Выйти

# Label of the Alias row on an Account's card.
account-alias = Псевдоним

# Button that unlocks an Account with its Recovery key, while it runs.
account-unlocking = Разблокировка…

# Button that unlocks an Account with its Recovery key.
account-unlock = Разблокировать

# Label of the row showing an Account's key fingerprint.
account-key-fingerprint = Отпечаток ключа

# Button that makes a new Recovery key, while it runs.
account-making-new-key = Создание нового ключа…

# Button that makes a new Recovery key; a dialog asks first.
account-make-new-key = Создать новый ключ восстановления…

# Tooltip of the button that copies the key fingerprint.
account-copy-fingerprint = Копировать отпечаток

# Button that closes the screen showing a new Recovery key.
account-done = Готово

# Button that copies the Recovery key, after it was copied.
account-copied = Скопировано

# Button that copies the Recovery key.
account-copy = Копировать

# Title of the dialog that asks before signing another Machine out. `{ $name }` is the Machine's name.
account-confirm-sign-out-title = Выйти из аккаунта на системе «{ $name }»?

# Body of that dialog. `{ $name }` is the Machine's name.
account-confirm-sign-out-description = «{ $name }» перестанет использовать этот аккаунт, и для нового входа понадобится новый код.

# Confirm button of that dialog.
account-confirm-sign-out-ok = Выйти

# Body of the dialog that asks before a new Recovery key is made. `{ $email }` is the Account's address; `{ $note }` says that the old key stops working.
account-confirm-new-key-description = Для { $email }. { $note }

# Confirm button of that dialog.
account-confirm-new-key-ok = Создать новый ключ

# Title of the dialog that asks before removing an Account from this Machine. `{ $email }` is the Account's address.
account-confirm-remove-title = Удалить { $email } с этой системы?

# Body of that dialog.
account-confirm-remove-description = Задачи и проекты аккаунта исчезнут с этой системы, как и изменения, которые не дошли до сервера синхронизации. То, что уже есть на сервере, там останется.

# Confirm button of that dialog.
account-confirm-remove-ok = Удалить

# Title of the dialog that asks before signing out of an Account on this Machine alone.
account-confirm-forget-title = Выйти только на этой системе?

# Body of that dialog.
account-confirm-forget-description = Задачи и проекты этого аккаунта исчезнут с этой системы. Сервер синхронизации не удалось уведомить, поэтому он по-прежнему считает эту систему подключённой и откажет ей во входе, пока сеанс этой системы не завершат с другой системы или со стороны сервера.

# Confirm button of that dialog; keep it short.
account-confirm-forget-ok = Выйти только здесь

# What the move dialog says when it can't count the Account's Skills, so it signs nothing out.
account-placement-unreadable = Не удалось прочитать навыки аккаунта и подсчитать, что будет удалено с этой системы. Закройте окно и повторите попытку.
