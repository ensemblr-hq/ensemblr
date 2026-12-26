## Every word about the one Machine that runs a Fleet's automations (ADR 0276): Repository → Scripts, Settings → Environments, the dialogs and the notices.

# The section of Repository → Scripts.
automation-machines-title = 자동화가 실행되는 곳

# Opens the Fleet section of Settings.
automation-machines-change = 변경

# Opens the Fleet section while no Machine is chosen.
automation-machines-choose = 기기 선택

# Over the rows. $machine is the selected Machine.
automation-machines-line-runs = 모든 저장소의 자동화는 { $machine }에서 실행돼요.

# Over the rows while the selected Machine waits. $machine is that one, $stopping the names it waits for, $count how many.
automation-machines-line-moving = { $count ->
    [one] { $stopping }의 실행이 멈추면 자동화가 { $machine }(으)로 옮겨 가요. 그곳에서 시작한 작업은 끝까지 실행돼요.
   *[other] { $stopping }의 실행이 멈추면 자동화가 { $machine }(으)로 옮겨 가요. 그곳에서 시작한 작업은 끝까지 실행돼요.
}

# Over the rows while nothing is chosen.
automation-machines-line-none = 선택한 기기가 없어서 어떤 자동화도 실행되지 않아요.

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = 업데이트 필요

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = 연결할 수 없음

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = 연결 중

# A row's pill: the selected Machine lacks the repository.
automation-machines-state-no-repository = 저장소 없음

# A row's pill: the Machine finishes its work before another takes over.
automation-machines-state-stopping = 멈추는 중

# A row's pill: the selected Machine waits for another to stop.
automation-machines-state-waiting = 대기 중

# A row's pill: the selected Machine hasn't asked its Fleet yet.
automation-machines-state-checking = 확인 중

# Under a row of another version.
automation-machines-note-older = 업데이트하기 전까지는 그곳에서 켠 것을 계속 실행할 수 있어요.

# Under the selected Machine's row while it can't be reached.
automation-machines-note-nothing-runs = 이 기기가 돌아올 때까지 아무것도 실행되지 않아요.

# Under an unreachable Machine that hasn't stopped. $machine is the selected one.
automation-machines-note-waits = { $machine }에서 이 기기를 기다려요.

# Under the selected Machine's row when it lacks the repository.
automation-machines-note-no-repository = 이 저장소가 그 기기에 없어요. 그곳에서 Workspace를 만들면 클론돼요.

# Under a row that is stopping. $machine takes over.
automation-machines-note-stopping = 새 작업은 시작하지 않아요. 하던 작업이 끝나면 { $machine }에서 이어받아요.

# Under the selected Machine's row while it waits. $stopping are the names.
automation-machines-note-waiting = { $stopping }의 실행이 멈추기를 기다려요.

# Under the selected Machine's row just after it started or woke.
automation-machines-note-checking = 먼저 플릿에 확인한 뒤 시작해요.

# Under a Machine reached over SSH only.
automation-machines-outside = 플릿 밖: 어떤 기기를 선택해도 그곳에서 켠 것은 실행돼요.

# Over the pane of a Machine outside the Fleet. $machine is it, $selected the selected Machine.
automation-machines-outside-selected = { $machine } 기기는 플릿에 없어서 { $selected }와 같은 자동화를 실행할 수 있어요.

# The same while nothing is selected. $machine is it.
automation-machines-outside-alone = { $machine } 기기는 플릿에 없어서 여기에서 켠 것을 따로 실행해요.

# A Machine lacks a tracker account. $tracker is Linear or Kaneo.
automation-machines-lacks-tracker = 그 기기에서 { $tracker }에 로그인하지 않았어요. 설정의 연동에서 연결하세요.

# A Machine lacks a forge sign-in. $forge is GitHub or GitLab; the command follows.
automation-machines-lacks-forge = 이슈를 맡으려면 { $forge } 로그인이 필요해요.

# The label of a Machine's limit picker.
automation-machines-limit-label = 동시에

# The limit picker's first choice.
automation-machines-limit-as-set = 설정대로

# What the first choice means.
automation-machines-limit-as-set-detail = 각 저장소에 정한 값

# Under the rows.
automation-machines-limit-hint = 동시에: 한 기기가 한 저장소의 이슈를 몇 개까지 함께 작업하는지 정해요. 그 기기의 모든 저장소에 적용되며 파일은 바뀌지 않아요.

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = { $machine }에 연결할 수 없어요.
automation-machines-held-connecting = { $machine }에 연결하고 있어요.

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = 이 저장소가 { $machine }에 없어요.

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = { $machine } 기기는 업데이트가 필요해요.

# The notice shown once after the upgrade.
automation-machines-notice = 자동화가 멈췄어요. 이제 플릿은 한 기기에서만 자동화를 실행해요.

# The notice's button.
automation-machines-notice-button = 기기 선택

# In "Copy settings to…".
automation-machines-copy-note = 어떤 자동화가 켜져 있고 어떤 기기에서 실행하는지는 그대로예요.

# The Fleet's card.
runs-on-title = 자동화를 실행하는 기기

# Under it.
runs-on-body = 이 기기만 모든 저장소의 자동화를 실행하고 이슈를 맡아요. 기기가 꺼져 있으면 아무것도 실행되지 않아요.

# The picker while nothing is chosen.
runs-on-choose = 기기 선택

# An alert while automations were on and nothing is chosen.
runs-on-stopped = 자동화가 멈췄어요. 자동화를 실행할 기기를 선택하세요.

# An alert while a reachable Machine hasn't stopped. $machine is it.
runs-on-waiting = { $machine }의 실행이 멈추기를 기다려요. 그곳에서 시작한 작업은 끝까지 실행돼요.

# The same when it can't be reached.
runs-on-waiting-unreachable = { $machine }의 실행이 멈추기를 기다리는데 연결할 수 없어요.
runs-on-waiting-older = { $machine }의 실행이 멈추기를 기다리는데 업데이트가 필요해요.

# Stops waiting for an unreachable Machine.
runs-on-give-up = 돌아오지 않아요

# An alert about a member on another version. $machine is it.
runs-on-older = { $machine } 기기는 다른 버전의 Ensemblr를 실행 중이라 그곳에서 켠 것을 계속 실행할 수 있어요. 이 규칙은 업데이트한 뒤에 적용돼요.

# Opens the four limits.
runs-on-limits = 이 선택의 한계

# A limit of the one-Machine rule.
runs-on-limit-removed = 제거했거나 기다리기를 그만둔 기기는 그 사실을 알 때까지 계속 새 실행을 시작해요. 이미 시작한 작업은 끝까지 실행돼요.

# A limit of the one-Machine rule.
runs-on-limit-apart = 아직 서로 만난 적 없는 기기는 각자 실행하고, 만나면 실행 중이던 것을 마무리해요. 서로 연결할 수 없는 기기에서 한 두 번의 선택은 만날 때까지 둘 다 실행될 수 있어요.

# A limit of the one-Machine rule.
runs-on-limit-again = 옮긴 뒤에 다시 준비된 이슈나 이전 기기에서 재개한 Session 때문에 두 번 시작될 수 있어요.

# A limit of the one-Machine rule.
runs-on-limit-backup = 오래된 백업에서 복원한 기기는 플릿에 연결할 때까지 자신이 아직 선택된 기기라고 여길 수 있어요.

# The question's title. $machine is the one given up on.
give-up-title = { $machine } 기기가 돌아오지 않나요?

# Its body. $selected stops waiting for $machine.
give-up-body = { $selected }에서 더는 기다리지 않아요. { $machine } 기기가 어딘가에 아직 켜져 있으면 플릿에 다시 연결할 때까지 그 기기도 자동화를 시작할 수 있어요. 이미 시작한 작업은 끝까지 실행돼요.
give-up-body-alone = 플릿에서 더는 기다리지 않아요. { $machine } 기기가 어딘가에 아직 켜져 있으면 플릿에 다시 연결할 때까지 그 기기도 자동화를 시작할 수 있어요. 이미 시작한 작업은 끝까지 실행돼요.

# Its button.
give-up-ok = 그만 기다리기

# Members that can't be reached now. $machines are their names.
give-up-unreachable = { $machines }에는 지금 연결할 수 없어서 나중에 알게 돼요. 그동안 그 기기에서 다른 기기를 선택하지 마세요.

# Added to the removal of the selected Machine. $machine is it.
give-up-remove-selected = 자동화가 이 기기에서 실행되므로 다른 기기를 선택할 때까지 멈춰요. { $machine } 기기가 어딘가에 아직 켜져 있으면 플릿에 다시 연결할 때까지 자동화를 시작할 수 있어요. 이미 시작한 작업은 끝까지 실행돼요.

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = { $machine }에서 자동화를 실행할까요?

# Its first sentence on a move. $machine runs them now.
choose-machine-move = 먼저 { $machine }의 실행이 멈춰요. 그곳에서 시작한 작업은 끝까지 실행돼요.

# Its first sentence on a first choice.
choose-machine-first = 이제부터 플릿의 다른 기기는 자동화를 실행하지 않아요.

# Over the list of automations.
choose-machine-turn-on = 그곳에서 켤 항목

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = { $marker } 표시가 있는 이슈

# Repositories the chosen Machine doesn't have. $machine is it, $repositories their names.
choose-machine-missing = { $machine }에 없는 저장소: { $repositories }

# The button. $machine is the one chosen.
choose-machine-ok = { $machine }에서 실행

# The button while it works.
choose-machine-working = 켜는 중…

# While the automations are read. $machine is the one chosen.
choose-machine-reading = { $machine }에서 실행할 수 있는 항목을 읽는 중…

# The Machine declares none. $machine is it.
choose-machine-empty = { $machine }에는 아직 자동화를 선언한 저장소가 없어요.

# The automations couldn't be read. $machine is it.
choose-machine-failed = { $machine }의 자동화를 읽지 못했어요.
choose-machine-selected-unread = { $machine }에서 지금 실행 중인 항목을 읽지 못했어요.

# An automation changed while the dialog was open. $name is the automation.
choose-machine-changed = 보는 동안 { $name }이(가) 바뀌었어요. 다시 확인하세요.
