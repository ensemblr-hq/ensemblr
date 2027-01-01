## What both apps say when a turn or an agent failed (ADR 0211, 0328).

ui-failure-rate-limit = { $agent }: достигнут лимит запросов тарифа.
ui-failure-billing = Аккаунт провайдера { $agent } не может оплатить этот ход.
ui-failure-refusal = Модель { $agent } отказалась отвечать.
ui-failure-crash-status = { $agent } остановился: его процесс завершился со статусом { $status }.
ui-failure-crash-killed = { $agent } остановился: его процесс был принудительно завершён.
ui-failure-disconnected = { $agent } потерял связь с провайдером.
ui-failure-not-signed-in = { $agent }: вход не выполнен или его срок истёк.
ui-failure-other = { $agent }: работа прервана из-за ошибки.
ui-failure-account-blocked = Провайдер { $agent } заблокировал этот аккаунт.
ui-failure-provider-unavailable = Провайдер { $agent } недоступен.
ui-failure-invalid-request = Провайдер { $agent } отклонил запрос.
ui-failure-model-unavailable = Модель { $agent } недоступна для этого аккаунта.
ui-failure-context-full = Диалог больше не помещается в контекстное окно { $agent }.
ui-failure-limit-output = { $agent }: достигнут лимит вывода модели для этого хода.
ui-failure-limit-turns = { $agent }: достигнут лимит ходов.
ui-failure-limit-spend = { $agent }: достигнут лимит расходов на этот ход.
ui-failure-limit-attempts = { $agent }: попытки закончились.
ui-failure-cancelled-harness = { $agent } отменил ход.
ui-failure-cancelled-hook = Хук остановил { $agent }.

ui-failure-agent-next-sign-in = Войдите и поручите эту работу снова.
ui-failure-agent-next-pi = Запустите pi в терминале, введите /login и поручите эту работу снова.
ui-failure-agent-next-plan = Проверьте тариф и оплату и поручите эту работу снова.
ui-failure-agent-next-wait = Подождите немного и поручите эту работу снова.
ui-failure-agent-next-model = Поручите эту работу снова с другой моделью.
ui-failure-agent-next-again = Эту работу можно поручить снова.

ui-failure-sign-in = Войти
ui-failure-switch-model = Сменить модель
ui-failure-open-status-page = Открыть страницу статуса
ui-failure-open-diagnostics = Открыть диагностику

ui-failure-details = Подробности
# Same as English.
ui-failure-http-status = HTTP { $status }
