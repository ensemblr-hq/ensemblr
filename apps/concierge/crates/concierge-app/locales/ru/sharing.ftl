## Sharing a Task: Collaborators, Conflict copies, Published copies and the Share picker.

# Why Invite is off for a Task in a Project.
sharing-in-a-project = Чтобы кого-то пригласить, вынесите задачу из проекта.

# What the Collaborators panel says to a Collaborator the starter removed. $owner is the starter's address.
sharing-removed-line = Вас удалили из этой задачи ({ $owner }).

# The owner's name in that sentence when the Task doesn't say who started it.
sharing-the-owner = Владелец

# What the Collaborators panel says to a Collaborator. $owner is the starter's address.
sharing-started-by = Автор задачи: { $owner }

# The label above the user's own message in a shared Task.
sharing-sender-you = Вы

# The line above the composer while one person in another Account types. $name is their address.
sharing-typing-one = { $name } печатает…

# The line above the composer while two people type.
sharing-typing-two = { $first } и { $second } печатают…

# The line above the composer while more than two people type. $first is one address, $count how many others.
sharing-typing-many = { $first } и ещё { $count } печатают…

# The Collaborators button's tooltip and the panel's heading.
sharing-collaborators = Участники

# What the panel says to the Account that started the Task. Claude Code, Codex and Pi are product names.
sharing-owner-note = Приглашайте пользователей своего сервера синхронизации. Сообщения каждого участника обрабатывает Claude Code, Codex или Pi на системе этого участника и под его учётной записью.

# What the panel says where the Collaborators would be, with none yet.
sharing-no-collaborators = В этой задаче пока больше никого нет.

# What the question before removing a Collaborator says follows.
sharing-remove-note = Задача перестанет доходить до их систем. То, что они уже получили, останется у них.

# The title of the question before removing a Collaborator. $email is their address.
sharing-remove-title = Удалить { $email }?

# The button beside an address that removes that Collaborator, and the confirm button of that question.
sharing-remove = Удалить

# The button that sends an invitation.
sharing-invite = Пригласить

# The label beside the Task's starter in the Collaborators panel. Keep it short.
sharing-started-the-task = Автор задачи

# What the badge says a Conflict copy is. A Conflict copy is the other version kept when two Machines changed the same file.
sharing-conflicts-message = Инструкции или память изменились на двух системах. Другая версия сохранена рядом.

# What the Publish panel says about who can read a copy.
sharing-publish-note = Опубликованную копию по её адресу может прочитать любой, кому это позволяет сервер синхронизации. Ходы, которые вы отправите позже, в ней не появятся.

# Why the Publish button is off while this Machine has no Account.
sharing-publish-sign-in-first = Чтобы опубликовать, войдите на сервер синхронизации в настройках.

# What the Publish button's tooltip says while it can be used.
sharing-publish-tooltip = Опубликовать

# What the panel says where the copies would be, with none yet.
sharing-publish-no-copies = У этой задачи нет опубликованных копий.

# The title of the question before a copy is unpublished.
sharing-unpublish-title = Снять копию с публикации?

# What that question says follows.
sharing-unpublish-note = Её адрес перестанет работать, а файлы будут удалены с сервера.

# The button that publishes, while the Task has no copy.
sharing-publish = Опубликовать

# The button that publishes once the Task has a copy; it makes a new copy at a new address.
sharing-publish-again = Опубликовать снова

# When a copy was published. $when is a relative time such as "5 minutes ago".
sharing-published-line = Опубликовано: { $when }

# What the panel says when a request arrives while another still runs.
sharing-publish-still-running = Дождитесь завершения текущего запроса.

# The Publish header button's label once the Task has copies. $count is how many.
sharing-published-count = Опубликовано: { $count }

# The Publish panel's heading.
sharing-published-copies = Опубликованные копии

# The button that opens the Account settings, shown in place of Publish while signed out.
sharing-open-account-settings = Открыть настройки аккаунта

# The button that copies a Published copy's address.
sharing-copy-address = Копировать адрес

# The button that opens a Published copy in the browser.
sharing-open = Открыть

# The button that unpublishes a copy, and the confirm button of that question.
sharing-unpublish = Снять с публикации

# The search field's placeholder in the Share picker.
sharing-picker-find-a-task = Найти задачу

# What the Share picker says while it reads the selected text.
sharing-picker-reading = Читаю выделенный текст…

# After the files the preview shows, how many more there are. $count is at least 1.
sharing-picker-more-files = и ещё { $count }

# After the links the preview shows, how many more there are. $count is at least 1.
sharing-picker-more-links = { $count ->
    [one] и ещё { $count } ссылка
    [few] и ещё { $count } ссылки
    [many] и ещё { $count } ссылок
   *[other] и ещё { $count } ссылки
}

# The picker's row that starts a new Task.
sharing-picker-new-task = Новая задача

# The new Task row, when the picker has chosen no Project.
sharing-picker-no-project = Без проекта

# The new Task row, naming the Project the Task goes in. $project is the Project's name.
sharing-picker-in-project = В проекте «{ $project }»

# The picker's title.
sharing-picker-title = Отправить в Concierge

# What the keys at the foot of the picker do. Tab, Enter, Esc and the arrows are key names.
sharing-picker-hint = ↑↓ выбор · Tab: проект для новой задачи · Enter: в поле ввода · Esc: отмена

# The line under the keys at the foot of the picker.
sharing-picker-nothing-sent = Ничего не отправится, пока вы не нажмёте «Отправить».

# The preview's first line when the Share holds nothing.
sharing-headline-nothing = Ничего



# Text in the preview's first line.
sharing-headline-text = Текст



# What the preview says when files were left out. $count is how many, $max the most a message takes.
sharing-left-out-files = { $count ->
    [one] Пропущен { $count } файл: на этом компьютере в сообщение входит не больше { $max } файлов.
    [few] Пропущено { $count } файла: на этом компьютере в сообщение входит не больше { $max } файлов.
    [many] Пропущено { $count } файлов: на этом компьютере в сообщение входит не больше { $max } файлов.
   *[other] Пропущено { $count } файла: на этом компьютере в сообщение входит не больше { $max } файлов.
}

# What the preview says when links were left out. $count is how many.
sharing-left-out-links = { $count ->
    [one] Пропущена { $count } ссылка.
    [few] Пропущено { $count } ссылки.
    [many] Пропущено { $count } ссылок.
   *[other] Пропущено { $count } ссылки.
}

# What the preview says when the shared text was cut. $kb is the size kept, in kilobytes.
sharing-left-out-text = Текст обрезан до первых { $kb } КБ.

# The preview's first line when the Share holds only files. $files is how many.
sharing-headline-files = { $files ->
    [one] { $files } файл
    [few] { $files } файла
    [many] { $files } файлов
    *[other] { $files } файла
}

# The preview's first line when the Share holds only links. $links is how many.
sharing-headline-links = { $links ->
    [one] { $links } ссылка
    [few] { $links } ссылки
    [many] { $links } ссылок
    *[other] { $links } ссылки
}

# The preview's first line when the Share holds files and links, such as "A file and a link".
sharing-headline-files-links = { $files ->
    [one] { $files } файл
    [few] { $files } файла
    [many] { $files } файлов
    *[other] { $files } файла
} и { $links ->
    [one] { $links } ссылка
    [few] { $links } ссылки
    [many] { $links } ссылок
    *[other] { $links } ссылки
}

# The preview's first line when the Share holds files and text, such as "2 files and text".
sharing-headline-files-text = { $files ->
    [one] { $files } файл
    [few] { $files } файла
    [many] { $files } файлов
    *[other] { $files } файла
} и текст

# The preview's first line when the Share holds links and text, such as "A link and text".
sharing-headline-links-text = { $links ->
    [one] { $links } ссылка
    [few] { $links } ссылки
    [many] { $links } ссылок
    *[other] { $links } ссылки
} и текст

# The preview's first line when the Share holds files, links and text, such as "2 files, 3 links and text".
sharing-headline-all = { $files ->
    [one] { $files } файл
    [few] { $files } файла
    [many] { $files } файлов
    *[other] { $files } файла
}, { $links ->
    [one] { $links } ссылка
    [few] { $links } ссылки
    [many] { $links } ссылок
    *[other] { $links } ссылки
} и текст
