## A Session's live status: the activity strip's trigger and popover, and the composer strip's refused model change.

# The activity strip's trigger while the Harness compacts; keep it short.
chat-status-compacting = Сжатие…

# The status popover's title while the Harness retries. Also the trigger's text when no attempt is known.
chat-status-retrying-title = Повторная попытка
# The status popover's title while the Harness compacts.
chat-status-compacting-title = Сжатие контекста
# The status popover's title while the Harness is silent. Also the trigger's text.
chat-status-unresponsive-title = Нет ответа

# A row label in the retry popover: when the next attempt happens.
chat-status-next-attempt = Следующая попытка
# A row label in the retry popover: the last error.
chat-status-last-error = Последняя ошибка
# A row label in the Not responding popover: how long the Harness has been silent.
chat-status-silent-for = Молчит уже

# The Stop button on the Not responding popover.
chat-status-stop = Остановить
# The line under Stop. $agent is the Harness's name, or "The Harness" when unknown.
chat-status-stop-line = Завершает только ход. { $agent } продолжает работать.
# The Harness's name in a sentence when the Session's Harness isn't known.
chat-status-the-harness = Харнесс

# The composer strip's button after a refused model change.
chat-status-pick-another-model = Выбрать другую модель
# The tooltip of that button.
chat-status-pick-another-model-tip = Открыть выбор модели.

# A length of silence in the trigger. $count is whole minutes, at least 1.
chat-status-minutes = { $count } мин
# The trigger while the Harness retries, with the attempt and its limit.
chat-status-retrying-of = Попытка { $attempt } из { $max }
# The trigger while the Harness retries, with the attempt only.
chat-status-retrying-attempt = Попытка { $attempt }
# The retry's countdown. $clock is m:ss.
chat-status-next-in = через { $clock }
# The trigger's line: the status, a dot, then its detail. Keep it short.
chat-status-with-tail = { $head } · { $tail }

# The trigger's tooltip while the Harness retries. $name is the Harness.
chat-status-tip-retrying = { $name } сам повторяет запрос.
# The trigger's tooltip while the Harness compacts. $name is the Harness.
chat-status-tip-compacting = { $name } сокращает контекст, чтобы продолжить.
# The trigger's tooltip while the Harness is silent. $name is the Harness.
chat-status-tip-unresponsive = { $name } давно ничего не сообщает. Перезапустите его или остановите ход.

# The popover's text while the Harness retries. $name is the Harness.
chat-status-body-retrying = Запрос не удался, и { $name } сам повторяет его. Ничего не потеряно.
# The popover's text while the Harness compacts. $name is the Harness.
chat-status-body-compacting = { $name } сжимает диалог, чтобы ход мог продолжиться.
# The popover's text while the Harness is silent. $name is the Harness.
chat-status-body-unresponsive = От { $name } нет вестей уже три минуты, пока идёт ход. Возможно, он завис. Ensemblr сам ничего не предпримет.

# The Restart button when the Harness isn't known.
chat-status-restart = Перезапустить
# The Restart button. $name is the Harness.
chat-status-restart-named = Перезапустить { $name }
# The line under Restart: what it does.
chat-status-restart-line = Завершает этот ход и оставляет сессию в простое до вашего следующего сообщения.
