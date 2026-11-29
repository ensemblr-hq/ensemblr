## The chat tab strip: tab labels, menus, the tooltip, and each Session's notification.

# A draft tab's label, and a Session's label before it has a name; keep it short.
chat-tabs-new-chat = 새 채팅
# The strip's new tab button.
chat-tabs-new-tab = 새 채팅 탭
# A tab's close button.
chat-tabs-close = 탭 닫기
# A working sub-agent's tab menu says this beside its Close row, which can't be picked until the sub-agent is idle.
chat-tabs-close-working = 작업 중
# A tab's menu: rename.
chat-tabs-rename = 이름 변경…
# The strip's accessible name.
chat-tabs-strip = 채팅 탭
# The rename field's placeholder.
chat-tabs-rename-placeholder = 탭 이름
# The Closed tabs button's tooltip.
chat-tabs-closed-tabs = 닫힌 탭

# A preview tab's accessible name. $name is its file.
chat-tabs-preview = { $name }, 미리보기
# A preview tab's tooltip, after its file on the first line. $path is the file.
chat-tabs-preview-tip =
    { $path }
    다음에 여는 파일로 미리보기를 바꿔요. 이 탭을 유지하려면 두 번 클릭해 주세요.

# The overflow menu's button; keep it short. $count is how many tabs it holds.
chat-tabs-more = { $count }개 더
# What a screen reader calls the overflow button. $more is its label, $marks what the hidden chats carry.
chat-tabs-more-name = { $more }. 표시되지 않은 채팅: { $marks }

# A tab's tooltip while a Continue at reset is armed. $said is what failed, $continues when it sends.
# Same as English.
chat-tabs-armed-line = { $said } · { $continues }
# A share of the context window, in a tab's tooltip. $percent is a whole percent.
chat-tabs-context = 컨텍스트 { $percent }%
# An unread tab's accessible name. $label is the tab's label.
chat-tabs-unread = { $label }, 읽지 않음

# A notice after a tab closed with messages still queued. $count is how many.
chat-tabs-dropped = 탭이 닫혀 대기 중이던 메시지 { $count }개가 사라졌어요.

# A Session's notification body. $workspace is the Workspace's name.
chat-tabs-finished = { $workspace }에서 작업 완료
# A Session's notification body when it asks a question.
chat-tabs-question = { $workspace }에서 질문이 왔어요
# A Session's notification body when it waits for an approval.
chat-tabs-approval = { $workspace }에서 승인이 필요해요
# A Session's notification body when its turn failed. $phrase says what failed.
chat-tabs-failed = { $workspace } · { $phrase }
# A Session's notification body when its Harness went silent during a turn.
chat-tabs-not-responding = { $workspace }에서 응답 없음

# The title of the confirmation before closing a tab.
chat-tabs-close-question = 이 탭을 닫을까요?
# The confirmation's button.
chat-tabs-close-anyway = 탭 닫기
# What closing a tab loses, under the question: a running turn.
chat-tabs-loss-turn = 에이전트가 아직 작업 중이에요. 탭을 닫으면 세션이 중지돼요.
# What closing a tab loses: queued messages. $count is how many.
chat-tabs-loss-queued = 대기 중인 메시지 { $count }개가 사라져요.
# What closing a tab loses: a message being written.
chat-tabs-loss-text = 작성 중인 메시지가 사라져요.

# A Session branch's tab until its summary lands.
chat-tabs-branching = 분기 중…
