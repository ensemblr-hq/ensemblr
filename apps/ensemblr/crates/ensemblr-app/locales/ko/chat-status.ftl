## A Session's live status: the activity strip's trigger and popover, and the composer strip's refused model change.

# The activity strip's trigger while the Harness compacts; keep it short.
chat-status-compacting = 컨텍스트 압축 중…

# The status popover's title while the Harness retries. Also the trigger's text when no attempt is known.
chat-status-retrying-title = 다시 시도 중
# The status popover's title while the Harness compacts.
chat-status-compacting-title = 컨텍스트 압축 중
# The status popover's title while the Harness is silent. Also the trigger's text.
chat-status-unresponsive-title = 응답 없음

# A row label in the retry popover: when the next attempt happens.
chat-status-next-attempt = 다음 시도
# A row label in the retry popover: the last error.
chat-status-last-error = 마지막 오류
# A row label in the Not responding popover: how long the Harness has been silent.
chat-status-silent-for = 무응답 시간

# The Stop button on the Not responding popover.
chat-status-stop = 중지
# The line under Stop. $agent is the Harness's name, or "The Harness" when unknown.
chat-status-stop-line = 현재 턴만 끝나요. { $agent } 프로세스는 계속 실행돼요.
# The Harness's name in a sentence when the Session's Harness isn't known.
chat-status-the-harness = 하네스

# The composer strip's button after a refused model change.
chat-status-pick-another-model = 다른 모델 선택
# The tooltip of that button.
chat-status-pick-another-model-tip = 모델 선택기 열기

# A length of silence in the trigger. $count is whole minutes, at least 1.
chat-status-minutes = { $count }분
# The trigger while the Harness retries, with the attempt and its limit.
chat-status-retrying-of = 다시 시도 중 ({ $attempt }/{ $max })
# The trigger while the Harness retries, with the attempt only.
chat-status-retrying-attempt = 다시 시도 중 ({ $attempt }회차)
# The retry's countdown. $clock is m:ss.
chat-status-next-in = { $clock } 후 재시도
# The trigger's line: the status, a dot, then its detail. Keep it short.
# Same as English.
chat-status-with-tail = { $head } · { $tail }

# The trigger's tooltip while the Harness retries. $name is the Harness.
chat-status-tip-retrying = { $name }이(가) 자동으로 다시 요청하고 있어요.
# The trigger's tooltip while the Harness compacts. $name is the Harness.
chat-status-tip-compacting = { $name }이(가) 작업을 계속하기 위해 컨텍스트를 압축하고 있어요.
# The trigger's tooltip while the Harness is silent. $name is the Harness.
chat-status-tip-unresponsive = { $name }이(가) 한동안 응답하지 않았어요. 다시 시작하거나 턴을 중지해 주세요.

# The popover's text while the Harness retries. $name is the Harness.
chat-status-body-retrying = 요청에 실패해 { $name }이(가) 자동으로 다시 시도하고 있어요. 지금까지의 내용은 그대로 유지돼요.
# The popover's text while the Harness compacts. $name is the Harness.
chat-status-body-compacting = { $name }이(가) 턴을 계속하기 위해 대화를 요약하고 있어요.
# The popover's text while the Harness is silent. $name is the Harness.
chat-status-body-unresponsive = 턴이 진행되는 동안 { $name }이(가) 3분 동안 응답하지 않았어요. 멈췄을 수 있어요. Ensemblr가 자동으로 조치하지는 않아요.

# The Restart button when the Harness isn't known.
chat-status-restart = 다시 시작
# The Restart button. $name is the Harness.
chat-status-restart-named = { $name } 다시 시작
# The line under Restart: what it does.
chat-status-restart-line = 현재 턴이 끝나고 다음 메시지를 보낼 때까지 세션이 대기해요.
