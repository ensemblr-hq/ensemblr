## Messages agents left for the user when no Concierge could take them: the sidebar's bell and its list.

# The list's heading, and the bell's name for assistive tools.
notifications-title = 에이전트의 메시지

# The bell's tooltip. $count is how many messages are unread.
notifications-unread = { $count ->
   *[other] ('other', '에이전트의 읽지 않은 메시지 { $count }개')
}

# What a message shows when its Workspace was removed since it arrived.
notifications-workspace-gone = 더 이상 존재하지 않는 워크스페이스

# A row's tooltip: opening it shows the sender's Workspace and clears the message.
notifications-open = 워크스페이스를 열고 이 메시지를 지웁니다

# What the list says when a message was opened but the daemon couldn't clear it; it stays listed.
notifications-offline = 데몬에 연결할 수 없어 메시지를 지우지 못했습니다. 목록에 그대로 남습니다.

# Why a message was written: the agent needs the user to decide.
notifications-reason-need-decision = 결정이 필요합니다

# Why a message was written: the agent can't go on.
notifications-reason-blocked = 막혔습니다

# Why a message was written: the agent thinks its instructions are wrong.
notifications-reason-brief-wrong = 지시 내용이 잘못된 것 같습니다

# Why a message was written: a progress update.
notifications-reason-progress = 진행 상황 알림

# Why a message was written: the agent finished.
notifications-reason-done = 완료되었습니다

# The title when an automation can't run. $automation is its name, $repository the repository's.
notifications-automation-cant-run = { $repository }에서 { $automation }을(를) 실행할 수 없어요

# The title when an automation starts to fail.
notifications-automation-failing = { $repository }에서 { $automation }이(가) 실패하고 있어요

# Under that title.
notifications-automation-failing-body = 최근 실행이 실패했어요.

# The body when git couldn't fetch, so nothing of a repository runs.
notifications-automation-fetch-failed-body = git 원격 저장소에서 최신 설정을 가져오지 못했어요. 가져올 때까지 새 작업은 시작되지 않아요.

# The title when a merged automation can be turned on.
notifications-automation-ready = { $repository }에서 { $automation }을(를) 켤 수 있어요

# Under that title.
notifications-automation-ready-body = 브랜치가 병합됐어요.

# The title when several automations can't run for one reason.
notifications-automation-cant-run-many = { $count ->
   *[other] 자동화 { $count }개를 실행할 수 없어요
}

# The title when several automations of one repository start to fail.
notifications-automation-failing-many = { $count ->
   *[other] { $repository }에서 자동화 { $count }개가 실패하고 있어요
}

# Under that title.
notifications-automation-failing-many-body = 최근 실행이 모두 실패했어요.

# The title when several automations of one repository can be turned on.
notifications-automation-ready-many = { $count ->
   *[other] { $repository }에서 자동화 { $count }개를 켤 수 있어요
}

# Under that title.
notifications-automation-ready-many-body = 브랜치가 병합됐어요.

# On a lock screen, with no names.
notifications-automation-cant-run-private = 실행할 수 없는 자동화가 있어요

# On a lock screen, with no names.
notifications-automation-failing-private = 실패하고 있는 자동화가 있어요

# On a lock screen, with no names.
notifications-automation-ready-private = 켤 수 있는 자동화가 있어요

# The button on the toast, which opens the repository's automations.
notifications-automation-review = 검토
