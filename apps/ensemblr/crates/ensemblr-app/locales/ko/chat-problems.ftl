## Why a turn failed or a Session didn't start: one short phrase per failure, shared by the row, the tab tooltip and the notification, and the words of Continue at reset.

# The switch on a rate limit's row.
chat-problems-continue-at-reset = 제한 해제 시 계속

# Under a prompt the daemon sent at the reset for the user's switch.
chat-problems-sent-at-reset = 제한 해제 시 전송됨

# Under a prompt the daemon sent at the reset for AFK.
chat-problems-sent-by-afk = 제한 해제 시 자리 비움 모드에서 전송됨

# A Session that never answered, in the start block's second sentence. The line under a prompt that wasn't sent while the start block says why.
chat-problems-not-sent-yet = 아직 보내지 않음

chat-problems-never-answered = 아직 응답하지 않았어요.

# The disclosure under a failure, a notice and a start block.
chat-problems-details = 상세 정보

# The toggle of a running sign-in's output, apart from the failure's own Details.
chat-problems-sign-in-output = 로그인 출력

# Retry's label, disabled, while the start it began runs.
chat-problems-starting = 시작 중…

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::RateLimit
chat-problems-phrase-hit-a-rate-limit = 요청 한도 도달

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Billing
chat-problems-phrase-stopped-on-billing = 결제 문제로 중지됨

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::NotSignedIn
chat-problems-phrase-lost-its-sign-in = 로그인 만료

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Refusal
chat-problems-phrase-declined = 거부됨

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Interrupted
chat-problems-phrase-was-stopped = 중지됨

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Crash
chat-problems-phrase-crashed = 비정상 종료

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Disconnected
chat-problems-phrase-lost-its-connection = 연결 끊김

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Other
chat-problems-phrase-failed = 실패

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::AccountBlocked
chat-problems-phrase-account-blocked = 계정 차단됨

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::ProviderUnavailable
chat-problems-phrase-provider-unavailable = 제공업체 이용 불가

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::InvalidRequest
chat-problems-phrase-request-rejected = 요청 거부됨

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::ModelUnavailable
chat-problems-phrase-model-unavailable = 모델 이용 불가

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::ContextFull
chat-problems-phrase-ran-out-of-context = 컨텍스트 한도 도달

# What a turn that hit `limit` is, in a few words. Case: Limit::Output
chat-problems-limit-phrase-hit-its-output-limit = 출력 한도 도달

# What a turn that hit `limit` is, in a few words. Case: Limit::Turns
chat-problems-limit-phrase-hit-its-turn-limit = 턴 한도 도달

# What a turn that hit `limit` is, in a few words. Case: Limit::Spend
chat-problems-limit-phrase-hit-its-spend-limit = 지출 한도 도달

# What a turn that hit `limit` is, in a few words. Case: Limit::Attempts
chat-problems-limit-phrase-ran-out-of-attempts = 시도 횟수 한도 도달

# What a turn cancelled `by` someone is, in a few words. Case: CancelledBy::Harness
chat-problems-cancelled-phrase-was-cancelled = 취소됨

# What a turn cancelled `by` someone is, in a few words. Case: CancelledBy::Hook
chat-problems-cancelled-phrase-stopped-by-a-hook = 훅으로 중지됨

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::RateLimit
chat-problems-mark-failed-rate-limited = 실패 (요청 한도)

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Refusal
chat-problems-mark-failed-the-model-refused = 실패 (모델 거부)

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Crash
chat-problems-mark-failed-the-agent-crashed = 실패 (에이전트 비정상 종료)

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Disconnected
chat-problems-mark-failed-lost-its-connection = 실패 (연결 끊김)

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Billing
chat-problems-mark-failed-billing = 실패 (결제 문제)

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Interrupted
chat-problems-mark-stopped = 중지됨

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::NotSignedIn
chat-problems-mark-failed-not-signed-in = 실패 (로그인 필요)

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Other
chat-problems-mark-failed = 실패

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::AccountBlocked
chat-problems-mark-failed-account-blocked = 실패 (계정 차단)

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::ProviderUnavailable
chat-problems-mark-failed-provider-unavailable = 실패 (제공업체 이용 불가)

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::InvalidRequest
chat-problems-mark-failed-request-rejected = 실패 (요청 거부)

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::ModelUnavailable
chat-problems-mark-failed-model-unavailable = 실패 (모델 이용 불가)

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::ContextFull
chat-problems-mark-failed-out-of-context = 실패 (컨텍스트 한도)

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::LimitReached
chat-problems-mark-failed-hit-a-limit = 실패 (한도 도달)

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Cancelled
chat-problems-mark-failed-cancelled = 실패 (취소됨)

# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::NotSignedIn
chat-problems-problem-phrase-lost-its-sign-in = 로그인 만료

# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::Directory
chat-problems-problem-phrase-can-t-open-its = 폴더를 열 수 없음

# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::Program
chat-problems-problem-phrase-can-t-run-its = 에이전트를 실행할 수 없음

# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::Unready  | StartCause::Unknown
chat-problems-problem-phrase-didn-t-start = 시작 실패

# What a Session whose Harness didn't start or resume is, in a few words. Case: ResumeProblem::NotFound
chat-problems-problem-phrase-lost-its-conversation = 대화를 찾을 수 없음

# What a Session whose Harness didn't start or resume is, in a few words. Case: ResumeProblem::Refused
chat-problems-problem-phrase-couldn-t-resume = 재개 실패

# What a mark says for a Session that didn't start or resume. Case: StartCause::NotSignedIn
chat-problems-problem-mark-failed-not-signed-in = 실패 (로그인 필요)

# What a mark says for a Session that didn't start or resume. Case: StartCause::Directory
chat-problems-problem-mark-failed-can-t-open = 실패 (폴더를 열 수 없음)

# What a mark says for a Session that didn't start or resume. Case: StartCause::Program
chat-problems-problem-mark-failed-can-t-run = 실패 (에이전트를 실행할 수 없음)

# What a mark says for a Session that didn't start or resume. Case: StartCause::Unready  | StartCause::Unknown
chat-problems-problem-mark-failed-didn-t-start = 실패 (시작할 수 없음)

# What a mark says for a Session that didn't start or resume. Case: ResumeProblem::NotFound
chat-problems-problem-mark-failed-lost-its-conversation = 실패 (대화를 찾을 수 없음)

# What a mark says for a Session that didn't start or resume. Case: ResumeProblem::Refused
chat-problems-problem-mark-failed-couldn-t-resume = 실패 (재개할 수 없음)

# The line under the start block's sentence: what to do about it. Case: StartCause::NotSignedIn, _)
chat-problems-start-next-sign-in-then-send = 로그인한 다음 다시 보내 주세요.

# The line under the start block's sentence: what to do about it. Case: StartCause::Directory, true)
chat-problems-start-next-check-the-folder-exists = 폴더가 있고 Ensemblr에서 읽을 수 있는지 확인한 뒤 다시 시도해 주세요.

# The line under the start block's sentence: what to do about it. Case: StartCause::Directory, false)
chat-problems-start-next-check-the-folder-exists-2 = 폴더가 있고 Ensemblr에서 읽을 수 있는지 확인한 뒤 메시지를 보내 주세요.

# The line under the start block's sentence: what to do about it. Case: StartCause::Program, true)
chat-problems-start-next-install-or-fix-it = 설정에서 설치하거나 문제를 해결한 뒤 다시 시도해 주세요.

# The line under the start block's sentence: what to do about it. Case: StartCause::Program, false)
chat-problems-start-next-install-or-fix-it-2 = 설정에서 설치하거나 문제를 해결한 뒤 메시지를 보내 주세요.

# The line under the start block's sentence: what to do about it. Case: StartCause::Unready  | StartCause::Unknown, true)
chat-problems-start-next-retry-or-check-diagnostics = 다시 시도하거나 진단에서 에이전트의 출력을 확인해 주세요.

# The line under the start block's sentence: what to do about it. Case: StartCause::Unready  | StartCause::Unknown, false)
chat-problems-start-next-sending-a-message-starts = 메시지를 보내면 다시 시작해요. 에이전트의 출력은 진단에서 확인할 수 있어요.

# The line under the start block's sentence: what to do about it. Case: ResumeProblem::NotFound
chat-problems-start-next-its-saved-conversation-is = 저장된 대화가 사라졌어요. 대화 기록은 여기서 계속 볼 수 있어요. 새 세션을 시작하면 별도의 대화가 열리고 작성 중인 메시지가 옮겨져요.

# The line under the start block's sentence: what to do about it. Case: ResumeProblem::Refused
chat-problems-start-next-retry-or-start-a = 다시 시도하거나 작성한 메시지로 새 세션을 시작해 주세요.

# The line under the start block's sentence: what to do about it. Case: ResumeProblem::NotFound
chat-problems-start-next-its-saved-conversation-is-2 = 저장된 대화가 사라졌어요. 대화 기록은 여기서 계속 볼 수 있어요. 새 세션은 별도의 대화로 시작돼요.

# The line under the start block's sentence: what to do about it. Case: ResumeProblem::Refused
chat-problems-start-next-sending-a-message-tries = 메시지를 보내 다시 시도하거나 새 세션을 시작해 주세요.


# The start block's first sentence. $agent is the Harness's name.
chat-problems-start-not-signed-in = { $agent } 에이전트에 로그인되어 있지 않아요.
chat-problems-start-directory = { $agent } 에이전트가 이 채팅의 폴더를 사용할 수 없어요.
chat-problems-start-program = { $agent } 에이전트를 이 기기에서 실행할 수 없어요.
# $status is the exit status it ended with.
chat-problems-start-exited = { $agent } 에이전트가 시작하는 중에 종료됐어요(상태 코드 { $status }).
chat-problems-start-unknown = { $agent } 에이전트가 시작되지 않았어요.
chat-problems-resume-not-found = { $agent } 에이전트에서 이 대화를 더 이상 찾을 수 없어요.
chat-problems-resume-refused = { $agent } 에이전트가 이 대화의 재개를 거부했어요.

# The tail of a rate limit's countdown line while a Continue at reset is armed. $time is a clock time.
chat-problems-continues-at = { $time }에 계속
# The same line when AFK armed it.
chat-problems-afk-continues-at = 자리 비움 모드에서 { $time }에 계속
# A tooltip's addition while a Continue at reset is armed.
chat-problems-tooltip-continues = { $time }에 계속
# The HTTP status line under a failure's detail. $status is the code.
# Same as English.
chat-problems-http-status = HTTP { $status }
# The start block's second sentence. $ago is how long ago, such as "4 min ago".
chat-problems-last-answered = 마지막 응답: { $ago }.
