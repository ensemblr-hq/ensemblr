## The keyring's, Machine Identities' and Secret rows' words.

# The Secrets pane's line while the computer that holds its Project isn't connected, so nothing it asks can be read or saved.
integrations-secrets-not-connected = 프로젝트가 있는 기기에 연결되어 있지 않아 시크릿을 읽거나 저장할 수 없어요.
# Why one Machine Identity's projects are missing from a merged picker. Case: auth-failed.
integrations-secrets-narrowed-auth-failed = 자격 증명이 거부되어 { $label }의 Infisical 프로젝트 목록을 가져올 수 없어요.
# Why one Machine Identity's projects are missing from a merged picker. Case: unreachable.
integrations-secrets-narrowed-unreachable = 인스턴스에 연결할 수 없어 { $label }의 Infisical 프로젝트 목록을 가져올 수 없어요.
# Why one Machine Identity's projects are missing from a merged picker. Case: keyring-unavailable.
integrations-secrets-narrowed-keyring-unavailable = 키링에서 클라이언트 시크릿을 읽지 못해 { $label }의 Infisical 프로젝트 목록을 가져올 수 없어요.
# Why one Machine Identity's projects are missing from a merged picker. Case: secret-missing.
integrations-secrets-narrowed-secret-missing = 키링에 클라이언트 시크릿이 없어 { $label }의 Infisical 프로젝트 목록을 가져올 수 없어요.
# What `failure` says. Case: keyring-unavailable.
integrations-secrets-failure-keyring-unavailable = 사용할 수 있는 키링이 없어요. 시크릿을 저장하기 전에 암호화 파일 저장소를 선택하세요.
# What `failure` says. Case: infisical-insecure-url.
integrations-secrets-failure-infisical-insecure-url = 이 기기의 인스턴스를 제외한 Infisical 연결에는 HTTPS를 사용하세요.
# What `failure` says. Case: infisical-auth-failed.
integrations-secrets-failure-infisical-auth-failed = Infisical에서 해당 클라이언트 ID와 클라이언트 시크릿을 거부했어요.
# What `failure` says. Case: infisical-unreachable.
integrations-secrets-failure-infisical-unreachable = Infisical에 연결할 수 없어요.
# What `failure` says. Case: unknown-infisical-account.
integrations-secrets-failure-unknown-infisical-account = 이 기기에 해당 머신 ID가 더 이상 없어요.
# What `failure` says. Case: infisical-no-account.
integrations-secrets-failure-infisical-no-account = 연결된 Infisical 인스턴스에 접근할 수 있는 머신 ID가 없어요.
# What `failure` says. Case: infisical-ambiguous-account.
integrations-secrets-failure-infisical-ambiguous-account = 이 시크릿 연결에 사용할 머신 ID를 선택하세요.
# What `failure` says. Case: invalid-env-name.
integrations-secrets-failure-invalid-env-name = API_KEY와 같은 환경 변수 이름을 사용하세요. ENSEMBLR_로 시작하는 이름은 예약되어 있어요.
# What `notice` says. Case: infisical-fallback-used.
integrations-secrets-notice-infisical-fallback-used = Infisical에서 응답하지 않아 지난번에 받은 값으로 실행했어요.
# What `notice` says. Case: infisical-unavailable.
integrations-secrets-notice-infisical-unavailable = Infisical에서 응답하지 않아 해당 변수 없이 프로세스를 시작했어요.
# What `notice` says. Case: infisical-no-account-for-link.
integrations-secrets-notice-infisical-no-account-for-link = 이 시크릿 연결과 일치하는 머신 ID가 이 기기에 없어요.
# What `notice` says. Case: weak-secret-store-in-use.
integrations-secrets-notice-weak-secret-store-in-use = 시크릿은 암호화된 파일에 있고 키는 그 옆에 있어요. 시스템 키링보다 보안 수준이 낮아요.
# A Secrets notice's fix, where a Workspace shows it.
integrations-secrets-open-secrets = 시크릿 설정 열기
# The tooltip of a Workspace's Secrets notice's ×.
integrations-secrets-hide-notice = Ensemblr를 다시 시작할 때까지 이 워크스페이스에서 숨기기
# The Project's link that no Machine Identity here can read.
integrations-secrets-no-identity = 이 기기에 이 연결을 읽을 수 있는 머신 ID가 없어 실행 시 시크릿을 가져올 수 없어요.
# Keyring.
integrations-secrets-keyring = 시크릿 저장소
# Keyring line.
integrations-secrets-keyring-line = 이 기기가 인증 정보와 시크릿을 보관하는 곳이에요.
# The same inside a Fleet: it stands above the three account lists.
integrations-secrets-keyring-line-fleet = 이 기기가 인증 정보와 시크릿을 보관하는 곳이에요. Linear, Kaneo, Infisical 계정은 플릿의 모든 기기와 공유돼요.
# The store's row in its card: where they are kept now.
integrations-secrets-stored-in = 저장 위치
# System keyring.
integrations-secrets-system-keyring = 시스템 키링
# Weak file.
integrations-secrets-weak-file = 암호화 파일(낮은 보안)
# Memory.
integrations-secrets-memory = 메모리에만 저장
# Unavailable.
integrations-secrets-unavailable = 사용할 수 없음
# Accept weak.
integrations-secrets-accept-weak = 암호화 파일 사용
# Confirm weak.
integrations-secrets-confirm-weak = 암호화 파일 사용
# Weak question.
integrations-secrets-weak-question = 시크릿을 암호화 파일에 저장할까요?
# Weak warning.
integrations-secrets-weak-warning = 파일은 암호화되지만 키가 그 옆에 저장돼요. 두 파일을 모두 읽을 수 있으면 시크릿을 복구할 수 있어요.
# Identities.
# Same as English.
integrations-secrets-identities = Infisical
# Identities line.
integrations-secrets-identities-line = 각 ID는 권한을 받은 Infisical 프로젝트만 읽을 수 있어요.
# Add identity.
integrations-secrets-add-identity = 머신 ID 추가
# Recheck.
integrations-secrets-recheck = 다시 확인
# Remove.
integrations-secrets-remove = 제거
# Remove line.
integrations-secrets-remove-line = 이 ID를 다시 추가할 때까지 이 ID로 연결된 프로젝트는 시크릿을 가져올 수 없어요.
# The question before removing a Machine Identity.
integrations-secrets-remove-question = { $label } 항목을 제거할까요?
# Connected.
integrations-secrets-connected = 연결됨
# Auth failed.
integrations-secrets-auth-failed = 클라이언트 자격 증명 거부됨
# Unreachable.
integrations-secrets-unreachable = 인스턴스에 연결할 수 없음
# Keyring unavailable.
integrations-secrets-keyring-unavailable = 키링을 사용할 수 없어 클라이언트 시크릿을 읽을 수 없어요.
# Secret missing.
integrations-secrets-secret-missing = 클라이언트 시크릿이 없어요. 머신 ID를 다시 추가하세요.
# Label.
integrations-secrets-label = 이름
# Site.
integrations-secrets-site = 인스턴스
# The hint under the instance field. $us and $eu are the two cloud addresses.
integrations-secrets-site-hint = 미국: { $us } · 유럽: { $eu }
# Client id.
integrations-secrets-client-id = 클라이언트 ID
# Client secret.
integrations-secrets-client-secret = 클라이언트 시크릿
# The fields' placeholders: an example where a label would only repeat.
integrations-secrets-label-placeholder = 예: production
# Client id placeholder.
integrations-secrets-client-id-placeholder = ID의 Universal Auth에서 확인
# Add.
integrations-secrets-add = 추가
# Cancel.
integrations-secrets-cancel = 취소
# Repo link.
integrations-secrets-repo-link = 시크릿 연결
# Repo link line.
integrations-secrets-repo-link-line = 연결에 Infisical 프로젝트, 환경, 경로를 지정해요. 값은 터미널이나 스크립트를 시작할 때만 가져와요.
# Secret rows.
integrations-secrets-secret-rows = 시크릿 항목
# Secret rows line.
integrations-secrets-secret-rows-line = 값은 쓰기 전용이에요. Ensemblr에는 이름과 새 값 입력란만 표시되고, 저장된 값은 표시되지 않아요.
# Value.
integrations-secrets-value = 새 값
# Delete.
integrations-secrets-delete = 삭제
# Delete line.
integrations-secrets-delete-line = 값이 이 기기에서 삭제되며 복구할 수 없어요.
# The question before deleting a secret.
integrations-secrets-delete-question = { $name } 항목을 삭제할까요?
# No link.
integrations-secrets-no-link = 이 저장소에 설정된 Infisical 연결이 없어요.
# Loading.
integrations-secrets-loading = 시크릿을 읽는 중…
# App scope.
integrations-secrets-app-scope = 앱
# Repository scope.
integrations-secrets-repository-scope = 저장소
# Workspace scope.
integrations-secrets-workspace-scope = 워크스페이스
# Link project.
integrations-secrets-link-project = 프로젝트
# Link environment.
integrations-secrets-link-environment = 환경
# Link path.
integrations-secrets-link-path = 경로
integrations-secrets-link-path-line = /는 환경의 루트 폴더를 읽습니다.
# Save link.
integrations-secrets-save-link = 연결 저장
# Save detected line.
integrations-secrets-save-detected-line = 저장하면 이 선택 사항을 .ensemblr/settings.toml에 기록해요.
# Detected.
integrations-secrets-detected = .infisical.json에서 감지됨
# Committed.
integrations-secrets-committed = .ensemblr/settings.toml에 저장됨
# Dismiss.
integrations-secrets-dismiss = 닫기
# Choose identity.
integrations-secrets-choose-identity = ID 선택
# Workspace.
integrations-secrets-workspace = 워크스페이스를 통해 저장
# Site needs https.
integrations-secrets-site-needs-https = 주소는 https://로 시작해요.
# Needs client id.
integrations-secrets-needs-client-id = ID의 클라이언트 ID를 입력하세요.
# Needs secret.
integrations-secrets-needs-secret = ID의 클라이언트 시크릿을 입력하세요.
# More than one Machine Identity matches the instance.
integrations-secrets-ambiguous-identity = 이 인스턴스와 일치하는 ID가 여러 개 있어요.
# The heading over the names a Secret resolves to.
integrations-secrets-resolved-names = 가져온 이름
# A stored Secret's line.
integrations-secrets-stored-here = 이 기기에 저장돼요. 값은 표시되지 않아요.
# Under the new Secret's name.
integrations-secrets-name-replaces = 기존 이름을 쓰면 그 값이 바뀌어요.
# Secrets with no Project chosen.
integrations-secrets-choose-project = 시크릿을 편집할 프로젝트를 선택하세요.
# A link whose Machine Identity is gone.
integrations-secrets-unknown-identity = 알 수 없는 ID
# What a computer-wide Secret reaches.
integrations-secrets-scope-everywhere = 이 기기의 모든 프로젝트와 워크스페이스에 적용돼요.
# What a Project's Secret reaches.
integrations-secrets-scope-project = 이 프로젝트의 모든 워크스페이스에 적용돼요.
# What a Workspace's Secret reaches.
integrations-secrets-scope-workspace = 선택한 워크스페이스에만 적용돼요.
# The empty list of machine identities.
integrations-secrets-no-identities = 머신 ID 없음
# The add row's name once an identity is listed.
integrations-secrets-another-identity = 다른 머신 ID
# The add dialog's line: what a machine identity is for.
integrations-secrets-add-identity-line = 머신 ID를 설정하면 이 기기에서 터미널이나 스크립트를 시작할 때 Ensemblr가 Infisical에서 프로젝트의 시크릿을 읽을 수 있어요.
# Under the client secret field.
integrations-secrets-secret-once = 한 번만 전송되며 이후에는 표시되지 않아요.

integrations-secrets-remove-line-fleet = 플릿의 모든 기기에서 제거돼요. 이를 통해 연결한 프로젝트는 다시 추가할 때까지 시크릿을 받지 못해요.

integrations-secrets-delete-line-fleet = 값이 플릿의 모든 기기에서 삭제되며 복구할 수 없어요.

integrations-secrets-stored-shared = 플릿과 공유돼요. 값은 표시되지 않아요.

integrations-secrets-stored-only-here = 이 기기에만 있어요. 값은 표시되지 않아요.

integrations-secrets-only-here = 이 기기에만

integrations-secrets-share-question = { $name } 값을 플릿과 공유할까요?

integrations-secrets-share-line = 플릿에 같은 이름의 항목이 이미 있어요. 이 값이 모든 기기에서 기존 값을 대체해요.

integrations-secrets-share-ok = 공유
