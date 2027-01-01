## What both apps say when a turn or an agent failed (ADR 0211, 0328).

ui-failure-rate-limit = { $agent }이(가) 요금제의 요청 한도에 도달했어요.
ui-failure-billing = { $agent }의 제공업체 계정에서 이 턴의 비용을 결제할 수 없어요.
ui-failure-refusal = { $agent }의 모델이 응답을 거부했어요.
ui-failure-crash-status = { $agent }이(가) 멈췄어요. 프로세스가 종료됐어요(상태 코드 { $status }).
ui-failure-crash-killed = { $agent }이(가) 멈췄어요. 프로세스가 강제 종료됐어요.
ui-failure-disconnected = { $agent }에서 제공업체와의 연결이 끊겼어요.
ui-failure-not-signed-in = { $agent }에 로그인되어 있지 않거나 로그인이 만료됐어요.
ui-failure-other = { $agent }이(가) 오류로 멈췄어요.
ui-failure-account-blocked = { $agent }의 제공업체가 이 계정을 차단했어요.
ui-failure-provider-unavailable = { $agent }의 제공업체를 이용할 수 없어요.
ui-failure-invalid-request = { $agent }의 제공업체가 요청을 거부했어요.
ui-failure-model-unavailable = 이 계정에서는 { $agent }의 모델을 사용할 수 없어요.
ui-failure-context-full = 대화가 { $agent }의 컨텍스트 창을 초과했어요.
ui-failure-limit-output = { $agent }이(가) 이 턴의 모델 출력 한도에 도달했어요.
ui-failure-limit-turns = { $agent }이(가) 턴 한도에 도달했어요.
ui-failure-limit-spend = { $agent }이(가) 이 턴의 지출 한도에 도달했어요.
ui-failure-limit-attempts = { $agent }이(가) 시도 횟수 한도에 도달했어요.
ui-failure-cancelled-harness = { $agent }에서 턴을 취소했어요.
ui-failure-cancelled-hook = 훅이 { $agent }을(를) 중지했어요.

ui-failure-agent-next-sign-in = 로그인한 뒤 이 작업을 다시 요청해 주세요.
ui-failure-agent-next-pi = 터미널에서 pi를 실행하고 /login을 입력한 뒤 이 작업을 다시 요청해 주세요.
ui-failure-agent-next-plan = 요금제와 결제 상태를 확인한 뒤 이 작업을 다시 요청해 주세요.
ui-failure-agent-next-wait = 잠시 기다린 뒤 이 작업을 다시 요청해 주세요.
ui-failure-agent-next-model = 다른 모델로 이 작업을 다시 요청해 주세요.
ui-failure-agent-next-again = 이 작업을 다시 요청할 수 있어요.

ui-failure-sign-in = 로그인
ui-failure-switch-model = 모델 전환
ui-failure-open-status-page = 상태 페이지 열기
ui-failure-open-diagnostics = 진단 열기

ui-failure-details = 상세 정보
# Same as English.
ui-failure-http-status = HTTP { $status }
