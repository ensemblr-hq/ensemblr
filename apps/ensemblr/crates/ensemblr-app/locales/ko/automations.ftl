## Every word of a Project's automations (ADR 0250): the section's rows, their refusals and the lines that name an automation elsewhere.

# The Automations section's title.
automations-title = 자동화

# What the section is for, under its title.

# The Project declares no automation.

# The automations are on their way.
automations-loading = 자동화를 읽는 중…

# An automation that has no run to show yet.
automations-never-ran = 아직 실행되지 않았습니다

# An automation's command changed while the section was open. $name is the automation.
automations-notice-changed = 보는 동안 { $name }이(가) 바뀌었습니다. 지금 실행하는 내용을 표시했습니다. 켜기 전에 확인하세요.

# The Project's automation checkout couldn't be updated. $reason is the daemon's reason.
automations-fetch-error = git 원격 저장소에서 최신 설정을 가져오지 못했어요: { $reason }. 가져올 때까지 새 작업은 시작되지 않아요. 목록에는 마지막으로 읽은 내용이 표시돼요.

# How often an automation fires. $every is a span such as 15m.
automations-every = { $every }마다

# How long a run may take before it is stopped. $timeout is a span such as 1h.
automations-timeout = { $timeout } 후 중지

# State chip: the automation is off.

# State chip: the automation is on.

# State chip: the declared command is not the one that was turned on.

# State chip: the latest run failed.

# Why a changed automation does not run.

# When the next run is due. $span is the time from now, such as 12m.

# A run's outcome: waiting in the Compute queue.
automations-outcome-queued = 대기 중

# A run's outcome: running now.
automations-outcome-running = 실행 중

# A run's outcome: it succeeded.
automations-outcome-succeeded = 성공

# A run's outcome: it failed.
automations-outcome-failed = 실패

# A run's outcome: it ran out of time.
automations-outcome-timed-out = 시간 초과

# A run's outcome: it was cancelled.
automations-outcome-cancelled = 취소됨

# A run's outcome: the checkout couldn't be fetched, so nothing ran.
automations-outcome-fetch-failed = 가져오기 실패

# The latest run. $outcome is its outcome, $span how long ago, such as 3h.
automations-last-run = { $outcome } · { $span } 전

# The latest run, with the code its command exited with. $outcome, $span, $code.
automations-last-run-exit = { $outcome } · { $span } 전 · 종료 코드 { $code }

# The switch's label and tooltip. $name is the automation.
automations-switch = { $name }을(를) 정해진 간격으로 실행

# Opens the latest run's log.

# Runs an automation now.
automations-run-now = 지금 실행

# Run now's tooltip while it can run.

# Run now's tooltip while the automation is off.

# Run now's tooltip while the command changed.

# Run now's tooltip while a run holds the Project.
automations-run-now-busy = 실행 중인 작업이 이 프로젝트를 쓰고 있습니다. 끝날 때까지 기다리세요.

# The log is on its way.
automations-log-loading = 로그를 읽는 중…

# The run wrote nothing.
automations-log-empty = 이 실행은 아무것도 기록하지 않았습니다.

# Only the end of the log is shown.
automations-log-truncated = 로그가 잘렸습니다. 끝부분만 표시합니다.

# Closes the log panel.
automations-log-close = 닫기

# What a Session an automation's run started says of its start. $name is the automation.
automations-started-by = 자동화 { $name }이(가) 시작함

# What a compute-queue job of an automation is for, in place of a Workspace's name.
automations-job-place = 자동화 { $project }/{ $automation }

# The title of a compute-queue job of an automation, in place of the label a Workspace job carries.
automations-job-title = 자동화 { $automation }

# The daemon refused: no such automation. $name.
automations-failure-unknown = 선언된 자동화 { $name }이(가) 없습니다.

# The daemon refused: the automation checkout isn't ready. $reason.
automations-failure-no-checkout = 프로젝트의 자동화 체크아웃이 준비되지 않았습니다: { $reason }

# The daemon refused: the command changed since it was shown. $name.
automations-failure-command-changed = { $name }이(가) 표시된 뒤에 바뀌었습니다.
automations-failure-repository-unknown = 읽을 저장소를 확인할 수 없어 { $name }을(를) 켜지 않았습니다. { $reason }

# The daemon refused: the automation is off. $name.
automations-failure-off = { $name }이(가) 꺼져 있습니다. 먼저 켜세요.

# The daemon refused: the command changed since it was turned on. $name.
automations-failure-changed = { $name }의 실행 내용이 켠 뒤에 바뀌었습니다. 다시 켜세요.

# The daemon refused: a run holds the Project. $running is the automation that runs.
automations-failure-busy = { $running }의 실행이 이 프로젝트를 쓰고 있습니다. 끝날 때까지 기다리세요.

# The daemon refused: no such run.
automations-failure-unknown-run = 그 실행은 더 이상 없습니다.

# The daemon refused: its store of automations failed.
automations-failure-store-failed = Ensemblr가 자동화 상태를 읽거나 쓰지 못했습니다.

# Run now's tooltip and refusal: another Machine runs automations. $machine is it.
automations-held-elsewhere = { $machine }에서만 실행돼요.
automations-held-repository-unreadable = { $machine }에서 이 저장소의 git 원격 저장소를 읽을 수 없어요. 해당 기기의 복제본을 확인하세요.
automations-held-unknown-work = { $machine }에 자동 착수로 만든 워크스페이스 '{ $workspace }'이(가) 아직 열려 있는데 어떤 이슈를 맡았는지 읽을 수 없어요. 그 워크스페이스를 보관하거나, 저장소가 없다면 다시 복제하세요.

# The same, and a switch's tooltip: no Machine is chosen.
automations-held-none = 먼저 자동화를 실행할 기기를 선택하세요.

# Run now's tooltip and refusal: the selected Machine waits. $stopping are the names.
automations-held-waiting = { $stopping }의 실행이 멈추기를 기다려요.

# Run now's tooltip and refusal: the Machine hasn't asked its Fleet yet.
automations-held-asking = 먼저 플릿에 확인해요. 잠시 뒤에 다시 시도하세요.

# Run now's tooltip and refusal: the Machine is leaving its Fleet.
automations-held-leaving = 이 기기는 플릿에서 나가는 중이에요.

# Run now's tooltip and refusal, the selected Machine's row and the Fleet's card: members don't admit it. $machine is the selected one, $machines the members.
automations-held-turned-away = { $machines }에서 { $machine }의 연결을 받아들이지 않아 { $machine }에서는 자동화가 시작되지 않아요. { $machine } 기기가 플릿에서 제거됐는지 { $machines }에서 확인하세요. 다시 돌아오지 않을 기기는 플릿에서 제거할 수 있어요.

# The daemon refused: the selection changed while the question was open.
automations-failure-selection-changed = 그사이 선택이 바뀌어서 아무것도 하지 않았어요.

# The daemon refused: the key names no member.
automations-failure-not-a-member = 그 기기는 더 이상 플릿에 없어요.

# Why nothing starts: $repository, on $machine, takes the same issues. $source is the kind of what they share and $name its name.
automations-held-shared = { $source ->
        [linear-team] { $machine }의 { $repository } 저장소는 같은 Linear 팀 { $name }의 이슈를 가져와요. 둘 다 한 기기에서 실행해야 해요.
        [linear-project] { $machine }의 { $repository } 저장소는 같은 Linear 프로젝트 { $name }의 이슈를 가져와요. 둘 다 한 기기에서 실행해야 해요.
        [kaneo] { $machine }의 { $repository } 저장소는 같은 Kaneo 프로젝트 { $name }의 이슈를 가져와요. 둘 다 한 기기에서 실행해야 해요.
       *[forge] { $machine }의 { $repository } 저장소도 { $name }의 이슈를 가져와요. 둘 다 한 기기에서 실행해야 해요.
    }
