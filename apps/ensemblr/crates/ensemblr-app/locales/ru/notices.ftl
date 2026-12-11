## Daemon notices: what went differently from what was asked, without failing. Each shows in a toast.

# A toast when the base branch wasn't refreshed first. $reason is one of the notices-refresh-skip messages.
notices-base-refresh-skipped = Базовая ветка не была обновлена заранее: { $reason }.
# A toast when a new Workspace started from the local base branch.
notices-forked-from-local-base = Начато от вашей локальной базовой ветки, которая опережает свою upstream-ветку.
# A toast when no base branch is known.
notices-no-base-branch = Базовая ветка неизвестна, поэтому сравнить изменения пока нельзя.
# A toast when archiving kept a branch the Workspace adopted.
notices-branch-kept-adopted = Ветка остаётся: рабочее пространство приняло её как свою.
# A toast when setup didn't run again.
notices-setup-skipped = Повторная настройка не понадобилась: её исходные данные не изменились.
# A toast when the archive script failed. $status is its exit status.
notices-archive-script-failed = Скрипт архивации завершился с ошибкой, статус { $status }.
# A toast when the archive script was cut short without a status.
notices-archive-script-unfinished = Скрипт архивации не завершился.
# A toast when restoring couldn't put the archived changes back.
notices-archived-changes-not-applied = С момента архивации ветка сдвинулась, поэтому архивные изменения не возвращены.
# A toast when a rename was refused and the Workspace kept its name.
notices-name-kept = Рабочее пространство сохранило прежнее имя.
# A toast when Continue started a branch from this one. $reason is one of the notices-forked-because messages.
notices-forked-from-head = Новая ветка начинается от этой и сохраняет прежнюю базу: { $reason }.

# Why Continue kept the previous base; reads after a colon, lowercase.
notices-forked-because-base-unresolved = не удалось получить базовую ветку
notices-forked-because-diverged = в ветке есть коммиты, которых нет в смерженном pull request или запросе на слияние
notices-forked-because-replay-conflicted = коммиты после head запроса конфликтуют с новой базой

# Why the base branch wasn't refreshed; reads after a colon, lowercase.
notices-refresh-skip-offline = вы не в сети
notices-refresh-skip-no-upstream = у неё нет upstream
notices-refresh-skip-diverged = она разошлась со своей upstream-веткой
notices-refresh-skip-dirty = в её рабочей копии есть изменения
notices-refresh-skip-checked-out = она открыта в другом месте
notices-refresh-skip-fetch-failed = не удалось выполнить fetch
