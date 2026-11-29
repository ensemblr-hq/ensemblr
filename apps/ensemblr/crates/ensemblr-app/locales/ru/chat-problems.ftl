## Why a turn failed or a Session didn't start: one short phrase per failure, shared by the row, the tab tooltip and the notification, and the words of Continue at reset.

# The switch on a rate limit's row.
chat-problems-continue-at-reset = Продолжить после сброса

# Under a prompt the daemon sent at the reset for the user's switch.
chat-problems-sent-at-reset = Отправлено при сбросе

# Under a prompt the daemon sent at the reset for AFK.
chat-problems-sent-by-afk = Отправлено AFK при сбросе

# A Session that never answered, in the start block's second sentence. The line under a prompt that wasn't sent while the start block says why.
chat-problems-not-sent-yet = Ещё не отправлено

chat-problems-never-answered = Он пока не отвечал.

# The disclosure under a failure, a notice and a start block.
chat-problems-details = Подробности

# The toggle of a running sign-in's output, apart from the failure's own Details.
chat-problems-sign-in-output = Вывод команды входа

# Retry's label, disabled, while the start it began runs.
chat-problems-starting = Запуск…

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::RateLimit
chat-problems-phrase-hit-a-rate-limit = Достигнут лимит запросов

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Billing
chat-problems-phrase-stopped-on-billing = Остановлено из-за оплаты

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::NotSignedIn
chat-problems-phrase-lost-its-sign-in = Вход потерян

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Refusal
chat-problems-phrase-declined = Отказ

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Interrupted
chat-problems-phrase-was-stopped = Остановлено

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Crash
chat-problems-phrase-crashed = Аварийно завершён

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Disconnected
chat-problems-phrase-lost-its-connection = Связь потеряна

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Other
chat-problems-phrase-failed = Сбой

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::AccountBlocked
chat-problems-phrase-account-blocked = Аккаунт заблокирован

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::ProviderUnavailable
chat-problems-phrase-provider-unavailable = Провайдер недоступен

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::InvalidRequest
chat-problems-phrase-request-rejected = Запрос отклонён

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::ModelUnavailable
chat-problems-phrase-model-unavailable = Модель недоступна

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::ContextFull
chat-problems-phrase-ran-out-of-context = Контекст исчерпан

# What a turn that hit `limit` is, in a few words. Case: Limit::Output
chat-problems-limit-phrase-hit-its-output-limit = Достигнут лимит вывода

# What a turn that hit `limit` is, in a few words. Case: Limit::Turns
chat-problems-limit-phrase-hit-its-turn-limit = Достигнут лимит ходов

# What a turn that hit `limit` is, in a few words. Case: Limit::Spend
chat-problems-limit-phrase-hit-its-spend-limit = Достигнут лимит расходов

# What a turn that hit `limit` is, in a few words. Case: Limit::Attempts
chat-problems-limit-phrase-ran-out-of-attempts = Попытки закончились

# What a turn cancelled `by` someone is, in a few words. Case: CancelledBy::Harness
chat-problems-cancelled-phrase-was-cancelled = Отменено

# What a turn cancelled `by` someone is, in a few words. Case: CancelledBy::Hook
chat-problems-cancelled-phrase-stopped-by-a-hook = Остановлено хуком

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::RateLimit
chat-problems-mark-failed-rate-limited = Сбой: лимит запросов

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Refusal
chat-problems-mark-failed-the-model-refused = Сбой: модель отказала

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Crash
chat-problems-mark-failed-the-agent-crashed = Сбой: агент аварийно завершился

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Disconnected
chat-problems-mark-failed-lost-its-connection = Сбой: связь потеряна

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Billing
chat-problems-mark-failed-billing = Сбой: оплата

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Interrupted
chat-problems-mark-stopped = Остановлено

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::NotSignedIn
chat-problems-mark-failed-not-signed-in = Сбой: вход не выполнен

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Other
chat-problems-mark-failed = Сбой

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::AccountBlocked
chat-problems-mark-failed-account-blocked = Сбой: аккаунт заблокирован

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::ProviderUnavailable
chat-problems-mark-failed-provider-unavailable = Сбой: провайдер недоступен

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::InvalidRequest
chat-problems-mark-failed-request-rejected = Сбой: запрос отклонён

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::ModelUnavailable
chat-problems-mark-failed-model-unavailable = Сбой: модель недоступна

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::ContextFull
chat-problems-mark-failed-out-of-context = Сбой: контекст исчерпан

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::LimitReached
chat-problems-mark-failed-hit-a-limit = Сбой: достигнут лимит

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Cancelled
chat-problems-mark-failed-cancelled = Сбой: отменено

# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::NotSignedIn
chat-problems-problem-phrase-lost-its-sign-in = Вход потерян

# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::Directory
chat-problems-problem-phrase-can-t-open-its = Не удаётся открыть папку

# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::Program
chat-problems-problem-phrase-can-t-run-its = Не удаётся запустить агента

# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::Unready  | StartCause::Unknown
chat-problems-problem-phrase-didn-t-start = Не запустился

# What a Session whose Harness didn't start or resume is, in a few words. Case: ResumeProblem::NotFound
chat-problems-problem-phrase-lost-its-conversation = Диалог потерян

# What a Session whose Harness didn't start or resume is, in a few words. Case: ResumeProblem::Refused
chat-problems-problem-phrase-couldn-t-resume = Не удалось продолжить

# What a mark says for a Session that didn't start or resume. Case: StartCause::NotSignedIn
chat-problems-problem-mark-failed-not-signed-in = Сбой: вход не выполнен

# What a mark says for a Session that didn't start or resume. Case: StartCause::Directory
chat-problems-problem-mark-failed-can-t-open = Сбой: не удаётся открыть папку

# What a mark says for a Session that didn't start or resume. Case: StartCause::Program
chat-problems-problem-mark-failed-can-t-run = Сбой: не удаётся запустить агента

# What a mark says for a Session that didn't start or resume. Case: StartCause::Unready  | StartCause::Unknown
chat-problems-problem-mark-failed-didn-t-start = Сбой: не запустился

# What a mark says for a Session that didn't start or resume. Case: ResumeProblem::NotFound
chat-problems-problem-mark-failed-lost-its-conversation = Сбой: диалог потерян

# What a mark says for a Session that didn't start or resume. Case: ResumeProblem::Refused
chat-problems-problem-mark-failed-couldn-t-resume = Сбой: не удалось продолжить

# The line under the start block's sentence: what to do about it. Case: StartCause::NotSignedIn, _)
chat-problems-start-next-sign-in-then-send = Войдите и отправьте снова.

# The line under the start block's sentence: what to do about it. Case: StartCause::Directory, true)
chat-problems-start-next-check-the-folder-exists = Проверьте, что папка существует и Ensemblr может её читать, и повторите.

# The line under the start block's sentence: what to do about it. Case: StartCause::Directory, false)
chat-problems-start-next-check-the-folder-exists-2 = Проверьте, что папка существует и Ensemblr может её читать, и отправьте сообщение.

# The line under the start block's sentence: what to do about it. Case: StartCause::Program, true)
chat-problems-start-next-install-or-fix-it = Установите или исправьте его в настройке и повторите.

# The line under the start block's sentence: what to do about it. Case: StartCause::Program, false)
chat-problems-start-next-install-or-fix-it-2 = Установите или исправьте его в настройке и отправьте сообщение.

# The line under the start block's sentence: what to do about it. Case: StartCause::Unready  | StartCause::Unknown, true)
chat-problems-start-next-retry-or-check-diagnostics = Повторите или посмотрите в диагностике, что он сообщил.

# The line under the start block's sentence: what to do about it. Case: StartCause::Unready  | StartCause::Unknown, false)
chat-problems-start-next-sending-a-message-starts = Отправка сообщения запустит его снова. В диагностике есть то, что он сообщил.

# The line under the start block's sentence: what to do about it. Case: ResumeProblem::NotFound
chat-problems-start-next-its-saved-conversation-is = Его сохранённый диалог пропал. Эту запись можно по-прежнему читать здесь; новая сессия станет отдельным диалогом, а ваше сообщение окажется в её черновике.

# The line under the start block's sentence: what to do about it. Case: ResumeProblem::Refused
chat-problems-start-next-retry-or-start-a = Повторите или начните новую сессию с вашим сообщением.

# The line under the start block's sentence: what to do about it. Case: ResumeProblem::NotFound
chat-problems-start-next-its-saved-conversation-is-2 = Его сохранённый диалог пропал. Эту запись можно по-прежнему читать здесь; новая сессия станет отдельным диалогом.

# The line under the start block's sentence: what to do about it. Case: ResumeProblem::Refused
chat-problems-start-next-sending-a-message-tries = Отправьте сообщение, чтобы повторить попытку, или начните новую сессию.


# The start block's first sentence. $agent is the Harness's name.
chat-problems-start-not-signed-in = { $agent }: вход не выполнен.
chat-problems-start-directory = { $agent } не может использовать папку этого чата.
chat-problems-start-program = { $agent } не может работать на этом компьютере.
# $status is the exit status it ended with.
chat-problems-start-exited = { $agent } завершился со статусом { $status } при запуске.
chat-problems-start-unknown = { $agent } не запустился.
chat-problems-resume-not-found = У { $agent } больше нет этого диалога.
chat-problems-resume-refused = { $agent } не стал продолжать этот диалог.

# The tail of a rate limit's countdown line while a Continue at reset is armed. $time is a clock time.
chat-problems-continues-at = продолжится в { $time }
# The same line when AFK armed it.
chat-problems-afk-continues-at = AFK продолжит в { $time }
# A tooltip's addition while a Continue at reset is armed.
chat-problems-tooltip-continues = продолжится в { $time }
# The HTTP status line under a failure's detail. $status is the code.
# Same as English.
chat-problems-http-status = HTTP { $status }
# The start block's second sentence. $ago is how long ago, such as "4 min ago".
chat-problems-last-answered = Последний ответ был { $ago }.
