automations-page-add = 추가
automations-page-add-pickup = 이슈 자동 착수…
automations-page-add-command = 예약 명령…
automations-page-add-pickup-button = 자동 착수 추가
automations-page-add-command-button = 예약 명령 추가
automations-page-add-own = 또는 직접 추가하세요
automations-page-factory = 팩토리 설정
automations-page-add-factory = 팩토리 설정
automations-page-factory-button = 설정
automations-page-factory-body = 에이전트가 이슈를 분류하고, 준비된 이슈마다 풀 리퀘스트를 열어요. 설정을 시작하면 메시지가 입력된 채팅이 새 워크스페이스에 열려요. 메시지를 보내고 브랜치를 병합한 뒤 여기서 자동 착수를 켜세요.
automations-page-creating = 워크스페이스 만드는 중…
automations-page-runs-on = 실행 기기
automations-page-use-default = 기본값 사용({ $machine })
automations-page-not-cloned-there = 거기에 복제 안 됨
automations-page-change-default = 기본값 변경…
automations-page-line-follows = 기본 기기를 사용해요. 이 저장소만 다른 기기를 선택할 수 있어요.
automations-page-line-own = 이 저장소에만 선택한 기기예요. 기본 기기: { $machine }.
automations-page-line-own-alone = 이 저장소에만 선택한 기기예요.
automations-page-line-no-remote = git 원격 저장소가 없으면 이 저장소는 항상 기본값을 사용해요.
automations-page-line-no-remote-elsewhere = git 원격 저장소가 없으면 이 저장소는 항상 기본값을 사용해요. { $machine }에는 저장소가 없어 아무것도 실행되지 않아요.
automations-page-line-same-issues = { $first }, { $second } 저장소는 같은 이슈를 가져오는데 { $second }은(는) { $machine }에서 실행돼요. 둘 다 한 기기에서 실행할 때까지 새 작업은 시작되지 않아요.
automations-page-line-stopping-shared = { $count ->
        [one] { $from } 기기가 이 저장소와 공유하는 이슈의 작업을 마치면 { $to }에서 시작해요.
       *[other] { $from } 기기가 이 저장소와 공유하는 이슈의 작업을 마치면 { $to }에서 시작해요.
    }
automations-page-line-no-fleet = 이 기기에서 실행돼요.
automations-page-line-outside = { $machine }은(는) 플릿에 없어요. 다른 기기에 무엇을 고르든 여기서 켠 것을 실행해요.
automations-page-line-none = 선택한 기기가 없어 아무것도 실행되지 않아요.

# Under Runs on: the Machine the user chose for this repository alone was removed from the Fleet.
automations-page-line-removed = 이 저장소에 선택한 기기가 플릿에서 빠졌어요. 다른 기기를 선택하세요.
automations-page-line-unreachable = { $machine }에 연결할 수 없어요. 아직 자동화가 실행 중일 수 있어요.
automations-page-line-outdated = { $machine }에서 실행하려면 Ensemblr 업데이트가 필요해요.
automations-page-line-stopping = { $count ->
       *[other] { $from }의 작업이 여기서 끝나면 { $to }에서 시작해요.
    }
automations-page-line-asking = { $machine }은(는) 먼저 플릿에 확인한 뒤 시작해요.
automations-page-line-not-cloned = 이 저장소는 { $machine }에 없어요. 거기에 워크스페이스를 만들면 복제돼요.
automations-page-new-workspace = 새 워크스페이스
automations-page-issues-from = 이슈 출처
automations-page-edit-in-issues = 이슈에서 편집
# Same as English.
automations-page-source = { $names } · { $tracker }
automations-page-pickups = 이슈 자동 착수
automations-page-commands = 예약 명령
automations-page-marked = { $marker } 표시가 있는 이슈
automations-page-not-merged = 병합 안 됨. { $workspace }을(를) 커밋하고 병합한 뒤 켜세요.
automations-page-open = { $workspace } 열기
automations-page-off = 꺼짐. 실행하려면 켜세요.
automations-page-off-no-machine = 꺼짐. 먼저 기기를 고르세요.
automations-page-off-connecting = 꺼짐. { $machine }에 연결 중이에요.
automations-page-off-unreachable = 꺼짐.
automations-page-off-outdated = 꺼짐. { $machine }에 업데이트가 필요해요.
automations-page-off-not-cloned = 꺼짐. 이 저장소는 { $machine }에 없어요.
automations-page-command-changed = 명령이 바뀌었어요. 확인한 뒤 켜세요.
automations-page-prompt-changed = 상태나 프롬프트가 바뀌었어요. 확인한 뒤 켜세요.
automations-page-links-changed = 이슈 연결이 바뀌었어요. 위에서 확인한 뒤 켜세요.
automations-page-repository-changed = 저장소가 바뀌었어요. 확인한 뒤 켜세요.
automations-page-no-machine = 선택한 기기가 없어요.
automations-page-connecting = { $machine }에 연결 중이에요.
automations-page-unreachable = { $machine }에 연결할 수 없어요.
automations-page-outdated = { $machine }에 업데이트가 필요해요.
automations-page-waiting = { $machines }이(가) 멈추길 기다리는 중이에요.
automations-page-held = 대기 중: ‘실행 기기’를 확인하세요.
automations-page-not-cloned = 이 저장소는 { $machine }에 없어요.
automations-page-signed-out = { $machine }이(가) { $tracker }에 로그인되어 있지 않아요.
automations-page-signed-out-command = { $machine }이(가) { $tracker }에 로그인되어 있지 않아요. { $machine }에서 다음을 실행하세요:
automations-page-connect = { $tracker } 연결
automations-page-cli-missing = { $machine }에 { $cli }이(가) 설치되어 있지 않아요.
automations-page-install-cli = { $cli } 설치
automations-page-no-source = 연결한 것이 없어 가져올 이슈가 없어요.
automations-page-link-issues = 이슈 연결
automations-page-unknown-marker = { $marker }(이)라는 상태나 레이블이 없어요.
automations-page-failed = { $ago } 전에 실패했어요.
automations-page-failed-exit = { $ago } 전에 실패: 종료 코드 { $code }.
automations-page-failed-reason = { $ago } 전에 실패: { $reason }
automations-page-running = { $span }째 실행 중.
automations-page-started = { $ago } 전: { $count }개 시작
automations-page-none-ready = { $ago } 전: 준비된 이슈 없음
automations-page-checked = { $ago } 전: 보관 대상 확인
automations-page-next = { $span } 후 다음 실행
automations-page-edit = 편집…
automations-page-show-run = 실행 보기
automations-page-runs = 실행 기록…
automations-page-took = { $span } 걸림
automations-page-remove-body = { $workspace }의 settings.toml에서 제거해요. 그 브랜치가 병합될 때까지는 실행돼요.
automations-page-remove-body-new = 새 워크스페이스에서 settings.toml의 항목을 제거해요. 그 브랜치가 병합될 때까지는 실행돼요.
automations-page-form-command-title = 예약 명령 추가
automations-page-form-command = 명령
automations-page-form-timeout = 중지 시간
automations-page-form-save-in = 저장 위치
automations-page-form-new-workspace = 새 워크스페이스
automations-page-form-next = 다음: 그 브랜치를 커밋하고 병합한 뒤 여기서 켜세요.
automations-page-form-next-in = 다음: { $workspace }을(를) 커밋하고 병합한 뒤 여기서 켜세요.
automations-page-form-again = 다음: 그 브랜치를 커밋하고 병합한 뒤 여기서 다시 켜세요. 그때까지는 꺼져 있어요.
automations-page-form-again-in = 다음: { $workspace }을(를) 커밋하고 병합한 뒤 여기서 다시 켜세요. 그때까지는 꺼져 있어요.
automations-page-problem-command = 명령을 입력하세요.
automations-page-problem-timeout = 정수와 s, m, h를 입력하세요. 예: 1h
automations-page-busy = 이 저장소의 워크스페이스를 만드는 중이에요. 잠시 후 다시 시도하세요.
# In Edit, when the merged block changed under the dialog.
automations-page-form-base-changed = 이 창을 연 뒤 기준 브랜치에서 { $name }이(가) 바뀌었어요. 아무것도 저장하지 않았어요. 다시 저장하면 그 변경이 내 버전으로 바뀌어요.
# In Edit, when the Workspace saved in holds neither the merged block nor the one shown.
automations-page-form-other-block = { $workspace }에는 다른 버전의 { $name }이(가) 있어요. 아무것도 저장하지 않았어요. 대신 새 워크스페이스에 저장하세요.
# After Remove or Keep, when its Workspace went meanwhile.
automations-page-target-gone = { $workspace }이(가) 보관되었거나 제거되어 아무것도 바꾸지 않았어요.
automations-page-at-once = 동시에 처리할 이슈
automations-page-at-once-line = 한 기기가 한 저장소에서 처리하는 이슈 수예요.
automations-page-repositories = 저장소
automations-page-cant-run = 실행할 수 없어요: { $cause }
automations-page-failing = 실패 중
automations-page-at-work = { $count }개 작업 중
automations-page-turned-off = 꺼짐
automations-page-idle = 대기 중
automations-page-missing = { $machines }에 연결할 수 없어요. 거기에만 있는 저장소는 빠져 있어요.
automations-page-none = 자동화가 있는 저장소가 아직 없어요.
automations-page-none-hint = 저장소의 자동화 페이지에서 추가하세요.
automations-page-runs-title = { $name }의 실행 기록
automations-page-runs-reading = 실행 기록을 읽는 중…
automations-page-runs-kept = 최근 50개의 실행이 보관돼요.
automations-page-runs-log = 로그 보기
automations-page-today = 오늘
automations-page-yesterday = 어제
automations-page-runs-span = { $from }~{ $to }
automations-page-runs-empty =
    { $count ->
       *[other] { $count }번 실행, 준비된 이슈 없음
    }
automations-page-runs-started = { $count }개 시작
automations-page-runs-left-out = 이슈 { $count }개 건너뜀
automations-page-runs-ended = { $outcome }: { $reason }
automations-page-source-file = { $names } · { $tracker } · `settings.toml`에서 가져옴
automations-page-source-own = { $names } · { $tracker } · 직접 만든 목록
automations-page-stopped = 중지됨: ‘실행 기기’를 확인하세요.
automations-page-cant-run-see = 실행할 수 없어요: 열어서 이유를 확인하세요
automations-page-signed-out-skipped = { $machine }이(가) { $tracker }에 로그인되어 있지 않아 그 이슈는 건너뛰어요.
automations-page-signed-out-skipped-command = { $machine }이(가) { $tracker }에 로그인되어 있지 않아 그 이슈는 건너뛰어요. { $machine }에서 다음을 실행하세요:
automations-page-cli-missing-skipped = { $machine }에 { $cli }이(가) 설치되어 있지 않아 { $tracker } 이슈는 건너뛰어요.
automations-page-repositories-line = 저장소를 열면 자동화를 실행할 기기를 바꿀 수 있어요.
automations-page-open-automations-of = { $repository } 자동화 열기
automations-page-show-all = 모두 표시
automations-page-show-less = 접기
automations-page-started-of = { $ago } 전: { $count }개 중 { $started }개 시작
automations-page-runs-started-of = { $count }개 중 { $started }개 시작
automations-page-shares-issues = { $machine }에서 실행되는 { $repository } 저장소와 같은 이슈를 가져와요.
automations-page-form-issues-from = 이슈를 가져오는 곳: { $sources }
automations-page-form-no-source = 아직 연결된 이슈가 없어요.
