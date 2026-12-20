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
