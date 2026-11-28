## The Connectors panel's words (ADR 0145): the trigger's tooltip, the panel's heading and note, each group's name, each status, and why a setting can't change.

# The panel's heading.
agent-connectors-heading = このセッションのコネクタ
# What the settings do, under the heading.
agent-connectors-about = オフ：エージェントは使えません。先に確認：呼び出しのたびに承認します。変更は次のツール呼び出しからこのセッションに反映されます。
# The list when the Harness loads none.
agent-connectors-none = このセッションでは { $harness } はコネクタを読み込みません。
# The list before the daemon said which Connectors the Session gets.
agent-connectors-listing = このセッションのコネクタは、開始後に表示されます。
# Under a list read from the repository, before the Harness reported.
agent-connectors-rest-later = 自分の設定のコネクタは、セッションの開始後に表示されます。
# The trigger's tooltip: how many the Session gets, once listed. Case: none.
agent-connectors-count-tip-none = このセッションのコネクタ
# A group's name, by where its Connectors come from. Case: project.
agent-connectors-source-project = このリポジトリの .mcp.json
# A group's name, by where its Connectors come from. Case: local.
agent-connectors-source-local = このリポジトリ用の自分の設定
# A group's name, by where its Connectors come from. Case: user.
agent-connectors-source-user = 自分の Claude Code 設定
# A group's name, by where its Connectors come from. Case: plugin.
agent-connectors-source-plugin = プラグイン
# A group's name, by where its Connectors come from. Case: claude-ai.
# Same as English.
agent-connectors-source-claude-ai = claude.ai
# A group's name, by where its Connectors come from. Case: managed.
agent-connectors-source-managed = 所属組織
# A group's name, by where its Connectors come from. Case: codex.
agent-connectors-source-codex = 自分の Codex 設定
# A group's name, by where its Connectors come from.
agent-connectors-source-other = その他
# A kind, in the icon's tooltip. Case: program-on-this-computer.
agent-connectors-kind-program-on-this-computer = このコンピューター上のプログラム
# A kind, in the icon's tooltip. Case: app-on-this-computer.
agent-connectors-kind-app-on-this-computer = このコンピューター上のアプリ
# A kind, in the icon's tooltip. Case: online-service.
agent-connectors-kind-online-service = オンラインサービス
# A status, under the title, for one that isn't connected.
agent-connectors-status-failed-with-error = 起動しませんでした：{ $error }
# A status, under the title, for one that isn't connected. Case: needs-auth.
agent-connectors-status-needs-auth = サインインが必要
# A status, under the title, for one that isn't connected. Case: pending.
agent-connectors-status-pending = 起動中
# A status, under the title, for one that isn't connected. Case: disabled.
agent-connectors-status-disabled = ハーネスの設定でオフになっています
# A status, under the title, for one that isn't connected. Case: unknown.
agent-connectors-status-unknown = 状態はセッションの開始後に表示されます
# Why a setting can't change, for `agent`'s Connectors.
agent-connectors-locked-harness-skips-gate = { $harness } は一部のツールを Ensemblr に確認せず実行するため、ここでは設定できません。
# What each setting does, in its picker.
agent-connectors-allowed-does = ツールはワークスペースの権限モードに従って実行されます
# Ask first.
agent-connectors-ask-first-does = どの権限モードでも、呼び出しのたびに承認します
# Off.
agent-connectors-off-does = ツールは拒否されますが、起動はします

# The trigger's tooltip: how many the Session gets, once listed.
agent-connectors-count-tip = { $count ->
   *[other] このセッションのコネクタ { $count }件
    }

# How many tools, after the title.
agent-connectors-tools = { $count ->
   *[other] ツール { $count }件
    }

# A status, under the title, for a Connector that didn't start, when no error is known.
agent-connectors-status-failed = 起動しませんでした
