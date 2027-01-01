## What both apps say when a turn or an agent failed (ADR 0211, 0328).

ui-failure-rate-limit = { $agent } が料金プランのレート制限に達しました。
ui-failure-billing = { $agent } のプロバイダーのアカウントでは、このターンの料金を支払えません。
ui-failure-refusal = { $agent } のモデルが回答を拒否しました。
ui-failure-crash-status = { $agent } が停止しました。プロセスがステータス { $status } で終了しました。
ui-failure-crash-killed = { $agent } が停止しました。プロセスが強制終了されました。
ui-failure-disconnected = { $agent } がプロバイダーとの接続を失いました。
ui-failure-not-signed-in = { $agent } はサインインしていないか、サインインの有効期限が切れています。
ui-failure-other = { $agent } がエラーで停止しました。
ui-failure-account-blocked = { $agent } のプロバイダーがこのアカウントをブロックしました。
ui-failure-provider-unavailable = { $agent } のプロバイダーが利用できません。
ui-failure-invalid-request = { $agent } のプロバイダーがリクエストを拒否しました。
ui-failure-model-unavailable = このアカウントでは { $agent } のモデルを利用できません。
ui-failure-context-full = 会話が { $agent } のコンテキストウィンドウに収まらなくなりました。
ui-failure-limit-output = { $agent } がこのターンのモデルの出力上限に達しました。
ui-failure-limit-turns = { $agent } がターン数の上限に達しました。
ui-failure-limit-spend = { $agent } がこのターンの利用額の上限に達しました。
ui-failure-limit-attempts = { $agent } が試行回数を使い切りました。
ui-failure-cancelled-harness = { $agent } がターンをキャンセルしました。
ui-failure-cancelled-hook = フックが { $agent } を停止しました。

ui-failure-agent-next-sign-in = サインインしてから、この作業をもう一度依頼してください。
ui-failure-agent-next-pi = ターミナルで pi を実行して /login と入力してから、この作業をもう一度依頼してください。
ui-failure-agent-next-plan = 料金プランと請求情報を確認してから、この作業をもう一度依頼してください。
ui-failure-agent-next-wait = 少し待ってから、この作業をもう一度依頼してください。
ui-failure-agent-next-model = 別のモデルで、この作業をもう一度依頼してください。
ui-failure-agent-next-again = この作業はもう一度依頼できます。

ui-failure-sign-in = サインイン
ui-failure-switch-model = モデルを切り替え
ui-failure-open-status-page = ステータスページを開く
ui-failure-open-diagnostics = 診断を開く

ui-failure-details = 詳細
# Same as English.
ui-failure-http-status = HTTP { $status }
