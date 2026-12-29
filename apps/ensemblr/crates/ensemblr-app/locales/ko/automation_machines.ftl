## Every word about the Machines that run a Fleet's automations (ADR 0276, 0316): the Default Machine card of You → Automations, Runs on of Repository → Automations and their dialogs.

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = 업데이트 필요

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = 연결할 수 없음

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = 연결 중

# The limit picker's first choice.
automation-machines-limit-as-set = 각 자동 착수의 한도 사용

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = { $machine }에 연결할 수 없어요.
automation-machines-held-connecting = { $machine }에 연결하고 있어요.

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = 이 저장소가 { $machine }에 없어요.

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = { $machine } 기기는 업데이트가 필요해요.

# In "Copy settings to…".
automation-machines-copy-note = 어떤 자동화가 켜져 있고 어떤 기기에서 실행하는지는 그대로예요.

# The Fleet's card.
runs-on-title = 기본 기기

# Under it.
runs-on-body = 자체 기기가 없는 모든 저장소의 자동화를 실행해요. 기기가 꺼져 있으면 실행되지 않아요.

# Over the repositories with a Machine of their own, under the default.
runs-on-except = 예외

# One of them. $repository is its name, $machine the Machine that runs it.
runs-on-exception = { $repository }({ $machine })

# One of them whose own Machine left the Fleet, a button that opens its page. $repository is its name.
runs-on-exception-removed = { $repository }(기기 선택 필요)

# What a sentence calls the repositories without a git remote.
automation-machines-no-remote-repository = git 원격 저장소가 없는 저장소

# While a Machine hasn't stopped work of another repository that takes the same issues. $machine is it.
runs-on-waiting-shared = { $machine } 기기가 이 저장소와 공유하는 이슈의 작업을 멈추기를 기다려요.

# The same when it can't be reached.
runs-on-waiting-shared-unreachable = { $machine } 기기가 이 저장소와 공유하는 이슈의 작업을 멈추기를 기다리는데 연결할 수 없어요.

# The same when it runs another Ensemblr version.
runs-on-waiting-shared-older = { $machine } 기기가 이 저장소와 공유하는 이슈의 작업을 멈추기를 기다리는데 업데이트가 필요해요.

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
runs-on-give-up = 그만 기다리기

# An alert about a member on another version. $machine is it.
runs-on-older = { $machine } 기기는 다른 버전의 Ensemblr를 실행 중이에요. 업데이트할 때까지 그곳에서 켠 것을 계속 실행할 수 있어요.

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
give-up-title = { $machine } 기기를 그만 기다릴까요?

# Its body. $selected stops waiting for it.
give-up-body = 돌아오지 않을 기기라면 이렇게 하세요. { $selected }에서 더는 멈추기를 기다리지 않아요.
give-up-body-alone = 돌아오지 않을 기기라면 이렇게 하세요. 플릿에서 더는 멈추기를 기다리지 않아요.

# After it, a paragraph of its own: what a Machine that is still on does. $machine is it.
give-up-still-on = { $machine } 기기가 어딘가에 아직 켜져 있으면 플릿에 다시 연결할 때까지 그 기기에서 자동화를 시작할 수 있어요. 이미 시작한 작업은 끝까지 실행돼요.

# Its button.
give-up-ok = 그만 기다리기

# Members that can't be reached now. $machines are their names.
give-up-unreachable = { $machines }에는 지금 연결할 수 없어서 나중에 알게 돼요. 그동안 그 기기에서 다른 기기를 선택하지 마세요.

# Added to the removal of the selected Machine.
give-up-remove-selected = 다른 기기를 선택할 때까지 자동화가 멈춰요.

# Added to the removal of a Machine that repositories chose for themselves. $repositories are their names.
give-up-remove-repositories = { $repositories }의 자동화는 다른 기기를 선택할 때까지 멈춰요.

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = { $machine }에서 자동화를 실행할까요?

# Its first sentence on a move. $machine runs them now.
choose-machine-move = { $count ->
        [one] { $machine }은(는) { $repositories }에서 이미 시작한 작업을 끝까지 해요. 다른 저장소는 그대로예요.
       *[other] { $machine }은(는) { $repositories }에서 이미 시작한 작업을 끝까지 해요. 다른 저장소는 그대로예요.
    }

# The title for repositories with a choice of their own. $repository is their names.
choose-machine-title-repository = { $machine }에서 { $repository }의 자동화를 실행할까요?

# The title when they go by the default again. $machine runs the default.
choose-machine-title-follow = 기본 기기인 { $machine }에서 { $repository }의 자동화를 실행할까요?

# The first sentence when the repository keeps its Machine and stops following the default.
choose-machine-stays = 기본값이 바뀌어도 { $repository } 저장소는 { $machine }에 남아요.

# The first sentence when a repository follows the default on the Machine it has.
choose-machine-follows = 이제부터 { $repository } 저장소는 기본값을 따라가요.

# The first sentence for a repository that no Machine ran yet.
choose-machine-first-repository = 이제부터 플릿의 다른 기기는 { $repository } 저장소를 실행하지 않아요.

# Under the default's choice: a repository that keeps its own Machine.
choose-machine-stays-own = { $repository } 저장소는 자체 기기인 { $machine }에 남아요.

# The same for a repository whose own Machine left the Fleet.
choose-machine-stays-removed = { $repository } 저장소는 다른 기기를 선택할 때까지 멈춰 있어요.

# The chosen Machine has no clone of the repository.
choose-machine-not-cloned = { $count ->
        [one] { $repository } 저장소는 { $machine }에 없어서, 거기에 워크스페이스를 만들기 전까지 자동화가 실행되지 않아요.
       *[other] { $repository } 저장소는 { $machine }에 없어서, 거기에 워크스페이스를 만들기 전까지 자동화가 실행되지 않아요.
    }

# The chosen Machine has the repository, which declares nothing.
choose-machine-empty-repository = { $repository } 저장소는 { $machine }에서 아직 자동화를 선언하지 않았어요.

# Why the choice is refused. $first and $second are repositories. $source is the kind of what they share and $name its name.
choose-machine-shared = { $source ->
        [linear-team] { $first }, { $second } 저장소는 같은 Linear 팀 { $name }의 이슈를 가져와요. 한 기기에서 실행해야 해요.
        [linear-project] { $first }, { $second } 저장소는 같은 Linear 프로젝트 { $name }의 이슈를 가져와요. 한 기기에서 실행해야 해요.
        [kaneo] { $first }, { $second } 저장소는 같은 Kaneo 프로젝트 { $name }의 이슈를 가져와요. 한 기기에서 실행해야 해요.
       *[forge] { $first }, { $second } 저장소는 모두 { $name }의 이슈를 가져와요. 한 기기에서 실행해야 해요.
    }

# The other ways out. Issues is the Repository page of that name.
choose-machine-shared-fix = { $second } 저장소에도 { $machine } 기기를 선택하거나, 이슈에서 연결을 바꾸세요.

# The button that moves the repositories that share issues together. $count is how many they are.
choose-machine-run-together = { $count ->
        [2] { $machine }에서 둘 다 실행
       *[other] { $machine }에서 모두 실행
    }

# The button that opens a repository's Issues page.
choose-machine-issues-of = { $repository }의 이슈

# Its first sentence on a first choice.
choose-machine-first = 이제부터 플릿의 다른 기기는 자동화를 실행하지 않아요.

# Over the list of automations.
choose-machine-turn-on = 그곳에서 켤 항목

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = { $marker } 표시가 있는 이슈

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
# When the default or a repository's Machine changed under the dialog.
choose-machine-stale = 이 창을 연 뒤 자동화를 실행하는 위치가 바뀌어 더는 아무것도 바꾸지 않았어요. 창을 닫고 다시 선택하세요.
# After a refusal, when some switches were turned before it. $names are automations.
choose-machine-switched = { $machine }에서 다음 스위치는 이미 바뀌었어요: { $names }
choose-machine-move-default = { $count ->
        [one] { $machine }은(는) 이미 시작한 작업을 끝까지 해요.
       *[other] { $machine }은(는) 이미 시작한 작업을 끝까지 해요.
    }
choose-machine-moves = { $count ->
        [one] 옮기는 저장소: { $repositories }.
       *[other] 옮기는 저장소: { $repositories }.
    }
