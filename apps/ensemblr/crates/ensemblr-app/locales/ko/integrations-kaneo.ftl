# Same as English.
integrations-kaneo-name = Kaneo
# The connect row's name while no account is listed.
integrations-kaneo-not-connected = 연결된 Kaneo 계정이 없어요
integrations-kaneo-description = 각 계정으로 소속된 모든 Kaneo 조직과 Kaneo 프로젝트에 접근합니다.
integrations-kaneo-connect = Kaneo 연결
integrations-kaneo-connect-key = API 키로 연결
integrations-kaneo-browser = 브라우저로 로그인
integrations-kaneo-address = Kaneo 주소
integrations-kaneo-address-help = Kaneo를 여는 주소입니다. localhost와 루프백을 제외하면 HTTPS를 사용하세요.
integrations-kaneo-api-address = API 주소 (선택 사항)
integrations-kaneo-key = API 키
integrations-kaneo-key-help = Kaneo의 Settings → Account → API Keys에서 키를 만드세요.
integrations-kaneo-key-required = API 키를 입력하거나 브라우저로 로그인하세요.
integrations-kaneo-connected = 연결됨
integrations-kaneo-reconnect = 다시 연결
integrations-kaneo-reconnect-required = 다시 연결 필요
integrations-kaneo-unreachable = 연결할 수 없음
integrations-kaneo-spec-refused = 사양 거부됨
integrations-kaneo-disconnect = 연결 해제
# The question the disconnect dialog asks.
integrations-kaneo-disconnect-title = 이 Kaneo 계정의 연결을 해제할까요?
integrations-kaneo-disconnect-body = 이 기기에서 해당 계정의 토큰과 캐시된 이슈를 제거해요.
integrations-kaneo-address-invalid = 유효한 HTTPS 주소를 입력하세요. HTTP는 localhost 또는 루프백만 허용됩니다.
integrations-kaneo-spec-notice = 이 Kaneo 인스턴스에 { $missing } 작업이 없습니다. { $floor }부터 지원됩니다.
integrations-kaneo-unauthorized = Kaneo가 자격 증명을 거부했습니다. 계정을 다시 연결하세요.
integrations-kaneo-rate-limited = Kaneo가 요청을 제한하고 있습니다. 나중에 다시 시도하세요.
integrations-kaneo-sign-in-timed-out = Kaneo 로그인 시간이 초과되었습니다. 다시 시도하세요.
integrations-kaneo-sign-in-denied = Kaneo 로그인이 거부되었습니다. 다시 시도하세요.
integrations-kaneo-sign-in-canceled = Kaneo 로그인이 취소되었습니다.
integrations-kaneo-ports-busy = 콜백 포트가 사용 중입니다. 다른 로그인을 닫고 다시 시도하세요.
integrations-kaneo-asset-host-refused = Kaneo가 첨부 파일 주소를 거부했습니다.
integrations-kaneo-narrowed = 일부 Kaneo 계정을 읽을 수 없어 캐시된 이슈를 표시합니다.
integrations-kaneo-close-out-skipped = 연결된 Kaneo 이슈를 닫을 수 없습니다.
integrations-kaneo-project-key-ambiguous = 이 키와 일치하는 Kaneo 프로젝트가 여러 개입니다. Kaneo 프로젝트 ID를 지정하세요.
integrations-kaneo-sync-paused = 요청 제한으로 Kaneo 동기화가 일시 중지되었습니다. 다음 새로 고침에서 계속됩니다.
# Same as English.
integrations-kaneo-account-line = { $user } 계정으로 로그인 · { $state }{ $has-refusal ->
        [yes] { " " }· { $refusal }
       *[no] { "" }
    }{ $has-expiry ->
        [yes] { " " }· { $expiry }
       *[no] { "" }
    }
integrations-kaneo-expires = 세션 만료: { $expiry }
integrations-kaneo-copy-note = Kaneo 자격 증명은 선택한 환경의 비밀 저장소에 한 번 복사됩니다.

# Same as English.
integrations-kaneo-account-name = { $name } · { $detail }
integrations-kaneo-account-name-both = { $name } · { $authority } · { $person }
# Same as English.
integrations-kaneo-copy-name = Kaneo: { $account }

integrations-kaneo-disconnect-body-fleet = 플릿의 모든 기기에서 토큰과 캐시된 이슈를 제거해요.
