## The composer: placeholders, the send key hint, the tray, the queue, the popups, the model picker and the context gauge.

# The empty field, in a draft tab and a Session's alike.
# $forge is github, gitlab or other; the field names the Project's own request kind.
chat-composer-placeholder = { $forge ->
    [github] 에이전트에 메시지 보내기. @ 파일 또는 채팅 첨부, # 이슈 또는 풀 리퀘스트 첨부, / 명령, ! 셸
    [gitlab] 에이전트에 메시지 보내기. @ 파일 또는 채팅 첨부, # 이슈 또는 병합 요청 첨부, / 명령, ! 셸
   *[other] 에이전트에 메시지 보내기. @ 파일 또는 채팅 첨부, # 이슈, 풀 리퀘스트 또는 병합 요청 첨부, / 명령, ! 셸
}

# The line in the box while the draft is a `!` shell command.
chat-composer-shell-cue = 독의 새 터미널에서 실행해요. 에이전트가 실행 내용을 지켜봐요.

# Send's tooltip while the draft is a `!` shell command.
chat-composer-run-in-dock = 독에서 실행

# Send with a `!` and no command after it.
chat-composer-shell-empty = ! 뒤에 명령을 입력하고 보내 주세요.

# The composer's accessible name.
chat-composer-field = 메시지

# The Send button.
chat-composer-send = 보내기

# The Stop button.
chat-composer-stop = 중지

# Stop's tooltip.
chat-composer-stop-tooltip = 턴 중지

# The attach button's tooltip.
chat-composer-attach = 파일 첨부

# A tray item's remove button.
chat-composer-remove = 제거

# An attachment chip's tooltip while the daemon stores it.
chat-composer-still-attaching = 첨부가 끝나면 열려요

# The opened tray's way back to two rows.
chat-composer-fewer-attachments = 접기

# The tooltip on the problem strip's close button.
chat-composer-dismiss = 닫기

# A token's mark while the daemon stores it.
chat-composer-storing = 첨부 중…

# The `#` popup with neither Linear nor GitHub to ask.
chat-composer-no-tracker = 연결된 이슈 트래커 없음

# The `#` popup when no issue or pull request matches.
chat-composer-no-issues = 검색에 맞는 이슈, 풀 리퀘스트 또는 병합 요청 없음

# The `#` popup while the daemon looks for issues and pull requests.
chat-composer-listing-issues = 이슈와 풀 리퀘스트, 병합 요청 찾는 중…

# The `/` popup when what was typed matches none.
chat-composer-no-commands = 검색에 맞는 슬래시 명령 없음

# The `/` popup when the agent listed none to match.
chat-composer-none-listed = 이 에이전트에서 제공하는 슬래시 명령 없음

# The `/` popup while the daemon looks up the agent's commands.
chat-composer-listing-commands = 슬래시 명령 찾는 중…

# The `@` popup with nothing to list.
chat-composer-no-files = 검색에 맞는 파일 없음

# The `@` popup when the search failed.
chat-composer-search-failed = 파일을 검색하지 못했어요

# The `@` popup while the index is still being built and nothing matched yet.
chat-composer-indexing-none = 파일 색인 생성 중. 아직 검색 결과가 없어요

# The `@` popup while the index is still being built.
chat-composer-indexing = 파일 색인 생성 중. 검색 결과가 더 나올 수 있어요

# The `@` popup past the index's cap.
chat-composer-capped = 이 워크트리의 일부만 검색할 수 있어요

# Why something couldn't go to the daemon.
chat-composer-not-connected = 데몬에 연결되어 있지 않아 메시지를 보내지 못했어요.

# Send while an attachment is still on its way.
chat-composer-still-storing = 첨부가 끝나면 보내 주세요.

# A file on this computer that couldn't be read to send to another one.
chat-composer-unreadable = 보내려는 파일을 읽지 못했어요.

# A folder dropped on a chat whose Workspace is on another computer.
chat-composer-folder-remote = 이 기기의 폴더를 다른 기기의 워크스페이스에 추가할 수 없어요. 파일을 첨부하거나 해당 기기의 폴더를 선택해 주세요.

# A pasted picture that couldn't be kept.
chat-composer-picture-unkept = 붙여넣은 이미지를 저장하지 못했어요.
# An attachment refused while its Workspace moves to another Environment.
chat-composer-switching = 워크스페이스의 환경을 전환하는 동안에는 첨부할 수 없어요. 전환이 끝나면 다시 시도하세요.

# Edit on a queued message that has already left the queue.
chat-composer-queued-gone = 이 메시지는 이미 대기열에서 빠졌어요. 초안은 그대로 있어요.

# A message refused because the Workspace blocks follow-ups.
chat-composer-blocked = 턴이 진행 중이에요. 후속 메시지는 턴이 끝난 뒤에 다시 보내거나 '지금 보내기'를 사용해 주세요.

# Retry or Edit prompt on a turn whose prompt the window no longer holds.
chat-composer-prompt-gone = 해당 턴의 프롬프트를 아직 불러오지 않았어요. 위로 스크롤해 프롬프트를 표시한 뒤 다시 시도해 주세요.

# The Continue recovery button label.
chat-composer-continue = 계속

# The strip's word on a queue a stop or a failure held.
chat-composer-parked = 턴이 중지되어 보류 중이에요. 재개하면 순서대로 보내요.

# Resume.
chat-composer-resume = 재개

# A queued message's buttons.
chat-composer-edit-queued = 편집

# Send a queued message at once, out of its turn.
chat-composer-send-queued-now = 지금 보내기

# A queued message's grip.
chat-composer-drag-queued = 드래그하여 순서 변경

# The model picker's button when the tab runs on the Harness's default.
chat-composer-default-model = 기본 모델

# The model picker's accessible name.
chat-composer-pick-model = 모델 선택

# The catalogue not there yet.
chat-composer-no-models = 데몬이 응답하면 모델 목록을 불러와요

# The gauge's popover title.
chat-composer-context = 컨텍스트 창

# The gauge of a window that was never measured.
chat-composer-not-measured = 아직 측정하지 않음

# Before an empty chat's suggested summaries of the Workspace's earlier chats.
chat-composer-earlier-chats = 이전 채팅

# An attachment chip's tooltip: what a click on it opens. $name is the attachment.
chat-composer-open-attachment = { $name } 열기
# A folder chip's tooltip: a click shows it in the file manager.
chat-composer-reveal-attachment = 파일 관리자에서 { $name } 보기
# A Linear issue chip's tooltip: a click opens it in the Issues view.
chat-composer-open-in-linear = Linear에서 { $name } 열기
# A GitHub issue or pull request chip's tooltip.
chat-composer-open-in-browser = 브라우저에서 { $name } 열기
# A Session chip's tooltip: a click brings its tab to the front.
chat-composer-show-chat = { $name }(으)로 이동
# A terminal chip's tooltip: a click shows it in the Dock.
chat-composer-show-terminal = 독에서 { $name } 보기
# The tray's count of the cards past its two rows; keep it short.
chat-composer-more-attachments = +{ $count }개 더

# A `#` row's tag for a Linear issue when its organization has no name; Linear is a product name.
# Same as English.
chat-composer-linear = Linear
# A `#` row's tag for a Linear issue: its organization, a dot and its state as its team names it.
# Same as English.
chat-composer-linear-tag = { $organization } · { $state }
# A `#` row's tag for a pull request (GitHub) or merge request (GitLab), which says its state in words as its mark does in shape. $forge is github, gitlab or other.
chat-composer-pull-request = { $forge ->
    [gitlab] 병합 요청
   *[other] 풀 리퀘스트
}
# A `#` row's tag for a draft pull or merge request. $forge is github, gitlab or other.
chat-composer-pull-request-draft = { $forge ->
    [gitlab] 병합 요청 초안
   *[other] 풀 리퀘스트 초안
}
# A `#` row's tag for a merged pull or merge request. $forge is github, gitlab or other.
chat-composer-pull-request-merged = { $forge ->
    [gitlab] 병합된 병합 요청
   *[other] 병합된 풀 리퀘스트
}
# A `#` row's tag for a closed pull or merge request. $forge is github, gitlab or other.
chat-composer-pull-request-closed = { $forge ->
    [gitlab] 닫힌 병합 요청
   *[other] 닫힌 풀 리퀘스트
}
# An `@` row's tag for another Session: what it is in its delegation tree, and whether its tab is closed.
chat-composer-tag-chat = 채팅
chat-composer-tag-chat-closed = 닫힌 채팅
chat-composer-tag-manager = 매니저
chat-composer-tag-manager-closed = 닫힌 매니저
chat-composer-tag-leaf = 리프
chat-composer-tag-leaf-closed = 닫힌 리프

# The queue's strip, over its messages. $count is how many.
chat-composer-queued = 대기 중인 메시지 { $count }개
# Why another Harness's model is disabled once a Session has sent. $model is the model.
chat-composer-other-harness = { $model } 모델을 사용하려면 새 채팅을 시작해 주세요

# A thinking level's name.
chat-composer-level-low = 낮음
chat-composer-level-medium = 보통
chat-composer-level-high = 높음
chat-composer-level-xhigh = 매우 높음
chat-composer-level-max = 최대

# The send key's hint when Enter sends.
chat-composer-send-hint-enter = ↵ 보내기 · ⇧↵ 줄바꿈
# The send key's hint when the secondary key sends. $key is the key glyph, ⌘↵ or Ctrl+↵.
chat-composer-send-hint-mod-enter = { $key } 보내기 · ↵ 줄바꿈

# Send's tooltip when a plain click starts a turn.
chat-composer-send-does-start = 보내기
# Send's tooltip when a plain click steers the running turn.
chat-composer-send-does-steer = 진행 중인 턴에 보내기. ⌥↵로 대기열에 추가
# Send's tooltip when a plain click queues the message.
chat-composer-send-does-queue = 이 턴이 끝나면 보내기. ⌘⇧↵로 지금 보내기
# Send's tooltip when follow-ups wait for the turn.
chat-composer-send-does-refuse = 후속 메시지는 턴이 끝날 때까지 대기. ⌘⇧↵로 지금 보내기

# Tokens used of the window's, in the gauge's popover. $used and $window are formatted counts.
chat-composer-tokens = { $window } 중 { $used }
# The share used, as the gauge's button shows it; keep it short.
# Same as English.
chat-composer-percent = { $percent }%
# The share used, in the gauge's popover.
chat-composer-percent-used = { $percent }% 사용
# The gauge's tooltip and accessible name when the window was never measured.
chat-composer-gauge-unmeasured = 컨텍스트 창 · 아직 측정하지 않음
# The gauge's tooltip and accessible name. $percent is the share used.
chat-composer-gauge = 컨텍스트 창 · { $percent }% 사용
# A suggested summary's tooltip. $title is its whole title, $ago how old it is.
chat-composer-attach-summary = { $ago }에 저장한 '{ $title }' 요약 첨부

# Send's tooltip. $does is what a click does, $hint the key hint.
# Same as English.
chat-composer-send-tip = { $does } · { $hint }
# A problem strip's sentence with the Harness's reason after it. $sentence has no final full stop.
chat-composer-with-reason = { $sentence } ({ $reason })

# A `#` row's tag for an issue that is closed. $forge is github, gitlab or other; GitHub and GitLab are product names.
chat-composer-issue-closed-tag = { $forge ->
    [github] 닫힌 GitHub 이슈
    [gitlab] 닫힌 GitLab 이슈
   *[other] 닫힌 이슈
}

chat-composer-open-in-kaneo = Kaneo에서 { $name } 열기
chat-composer-open-in-issues = 이슈 보기에서 { $name } 열기
