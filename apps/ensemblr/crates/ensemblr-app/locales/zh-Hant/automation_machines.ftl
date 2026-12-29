## Every word about the Machines that run a Fleet's automations (ADR 0276, 0316): the Default Machine card of You → Automations, Runs on of Repository → Automations and their dialogs.

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = 需要更新

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = 無法連線

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = 連線中

# The limit picker's first choice.
automation-machines-limit-as-set = 使用各自動接手的上限

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = 無法連線至 { $machine }。
automation-machines-held-connecting = 正在連線至 { $machine }。

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = { $machine } 上沒有這個儲存庫。

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = { $machine } 需要更新。

# In "Copy settings to…".
automation-machines-copy-note = 哪些自動化已開啟、由哪部裝置執行，維持不變。

# The Fleet's card.
runs-on-title = 預設裝置

# Under it.
runs-on-body = 為所有沒有專屬裝置的儲存庫執行自動化。它關機時，這些自動化不會執行。

# Over the repositories with a Machine of their own, under the default.
runs-on-except = 例外

# One of them. $repository is its name, $machine the Machine that runs it.
runs-on-exception = { $repository }（{ $machine }）

# One of them whose own Machine left the Fleet, a button that opens its page. $repository is its name.
runs-on-exception-removed = { $repository }（請選擇裝置）

# What a sentence calls the repositories without a git remote.
automation-machines-no-remote-repository = 沒有 git 遠端的儲存庫

# While a Machine hasn't stopped work of another repository that takes the same issues. $machine is it.
runs-on-waiting-shared = 正在等待 { $machine } 停止處理此儲存庫共用的議題。

# The same when it can't be reached.
runs-on-waiting-shared-unreachable = 正在等待 { $machine } 停止處理此儲存庫共用的議題，但無法連線到它。

# The same when it runs another Ensemblr version.
runs-on-waiting-shared-older = 正在等待 { $machine } 停止處理此儲存庫共用的議題，但它需要更新。

# The picker while nothing is chosen.
runs-on-choose = 選擇裝置

# An alert while automations were on and nothing is chosen.
runs-on-stopped = 你的自動化已停止。請選擇執行它們的裝置。

# An alert while a reachable Machine hasn't stopped. $machine is it.
runs-on-waiting = 正在等待 { $machine } 停止。那裡已開始的工作會執行到結束。

# The same when it can't be reached.
runs-on-waiting-unreachable = 正在等待 { $machine } 停止，但無法連線至它。
runs-on-waiting-older = 正在等待 { $machine } 停止，但它需要更新。

# Stops waiting for an unreachable Machine.
runs-on-give-up = 停止等待

# An alert about a member on another version. $machine is it.
runs-on-older = { $machine } 執行的是另一個版本的 Ensemblr。更新之前，它仍可能執行在那裡開啟的項目。

# Opens the four limits.
runs-on-limits = 此選擇的限制

# A limit of the one-Machine rule.
runs-on-limit-removed = 你移除或放棄的裝置，在得知此事之前仍會啟動新的執行。它已經啟動的工作會執行到結束。

# A limit of the one-Machine rule.
runs-on-limit-apart = 尚未相遇的裝置各自執行，相遇時會把正在執行的做完。在彼此無法連線的裝置上做出的兩次選擇，在相遇之前可能同時執行。

# A limit of the one-Machine rule.
runs-on-limit-again = 切換之後，再次就緒的議題，或你在舊裝置上繼續的 Session，可能導致第二次啟動。

# A limit of the one-Machine rule.
runs-on-limit-backup = 從舊備份還原的裝置，在連上裝置群組之前可能以為自己仍被選中。

# The question's title. $machine is the one given up on.
give-up-title = 停止等待 { $machine }？

# Its body. $selected stops waiting for it.
give-up-body = 如果它不會再回來，請這樣做。之後 { $selected } 不再等待它停止。
give-up-body-alone = 如果它不會再回來，請這樣做。之後你的裝置群組不再等待它停止。

# After it, a paragraph of its own: what a Machine that is still on does. $machine is it.
give-up-still-on = 如果 { $machine } 仍在某處開著，在重新連上裝置群組之前，它仍可能啟動自動化。它已經啟動的工作會執行到結束。

# Its button.
give-up-ok = 停止等待

# Members that can't be reached now. $machines are their names.
give-up-unreachable = 現在無法連線至 { $machines }，它稍後才會得知。在此期間請勿在那裡選擇其他裝置。

# Added to the removal of the selected Machine.
give-up-remove-selected = 在你選擇另一部裝置之前，自動化會停止。

# Added to the removal of a Machine that repositories chose for themselves. $repositories are their names.
give-up-remove-repositories = 在你為 { $repositories } 選擇另一部裝置之前，它們的自動化會停止。

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = 要在 { $machine } 上執行自動化嗎？

# Its first sentence on a move. $machine runs them now.
choose-machine-move = { $count ->
        [one] { $machine } 會完成已為 { $repositories } 開始的工作。你的其他儲存庫維持不變。
       *[other] { $machine } 會完成已為 { $repositories } 開始的工作。你的其他儲存庫維持不變。
    }

# The title for repositories with a choice of their own. $repository is their names.
choose-machine-title-repository = 要在 { $machine } 上執行 { $repository } 嗎？

# The title when they go by the default again. $machine runs the default.
choose-machine-title-follow = 要在預設裝置 { $machine } 上執行 { $repository } 嗎？

# The first sentence when the repository keeps its Machine and stops following the default.
choose-machine-stays = 預設值變更時，{ $repository } 仍在 { $machine } 上。

# The first sentence when a repository follows the default on the Machine it has.
choose-machine-follows = 此後，{ $repository } 跟隨預設值。

# The first sentence for a repository that no Machine ran yet.
choose-machine-first-repository = 此後，裝置群組中的其他裝置不再執行 { $repository }。

# Under the default's choice: a repository that keeps its own Machine.
choose-machine-stays-own = { $repository } 仍在其專屬裝置 { $machine } 上。

# The same for a repository whose own Machine left the Fleet.
choose-machine-stays-removed = 在你為 { $repository } 選擇另一部裝置之前，它會保持停止。

# The chosen Machine has no clone of the repository.
choose-machine-not-cloned = { $count ->
        [one] { $repository } 不在 { $machine } 上，因此在你於那裡建立工作區之前，其自動化不會執行。
       *[other] { $repository } 不在 { $machine } 上，因此在你於那裡建立工作區之前，其自動化不會執行。
    }

# The chosen Machine has the repository, which declares nothing.
choose-machine-empty-repository = { $repository } 在 { $machine } 上尚未宣告任何自動化。

# Why the choice is refused. $first and $second are repositories. $source is the kind of what they share and $name its name.
choose-machine-shared = { $source ->
        [linear-team] { $first } 和 { $second } 從同一個 Linear 團隊 { $name } 接手議題。它們必須在同一部裝置上執行。
        [linear-project] { $first } 和 { $second } 從同一個 Linear 專案 { $name } 接手議題。它們必須在同一部裝置上執行。
        [kaneo] { $first } 和 { $second } 從同一個 Kaneo 專案 { $name } 接手議題。它們必須在同一部裝置上執行。
       *[forge] { $first } 和 { $second } 都從 { $name } 接手議題。它們必須在同一部裝置上執行。
    }

# The other ways out. Issues is the Repository page of that name.
choose-machine-shared-fix = 為 { $second } 也選擇 { $machine }，或在「議題」中變更它的連結。

# The button that moves the repositories that share issues together. $count is how many they are.
choose-machine-run-together = { $count ->
        [2] 兩者都在 { $machine } 上執行
       *[other] 全部在 { $machine } 上執行
    }

# The button that opens a repository's Issues page.
choose-machine-issues-of = { $repository } 的議題

# Its first sentence on a first choice.
choose-machine-first = 此後，裝置群組中的其他裝置不再執行自動化。

# Over the list of automations.
choose-machine-turn-on = 在那裡開啟

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = 標記為 { $marker } 的議題

# The button. $machine is the one chosen.
choose-machine-ok = 在 { $machine } 上執行

# The button while it works.
choose-machine-working = 正在開啟…

# While the automations are read. $machine is the one chosen.
choose-machine-reading = 正在讀取 { $machine } 可以執行的項目…

# The Machine declares none. $machine is it.
choose-machine-empty = { $machine } 上還沒有儲存庫宣告自動化。

# The automations couldn't be read. $machine is it.
choose-machine-failed = 無法讀取 { $machine } 的自動化。
choose-machine-selected-unread = 無法讀取 { $machine } 上目前執行的內容。

# An automation changed while the dialog was open. $name is the automation.
choose-machine-changed = 檢視期間 { $name } 發生了變化。請再檢查一次。
# When the default or a repository's Machine changed under the dialog.
choose-machine-stale = 開啟此視窗後，自動化的執行位置發生了變化，因此未再做任何變更。請關閉視窗，然後重新選擇。
# After a refusal, when some switches were turned before it. $names are automations.
choose-machine-switched = { $machine } 上的這些開關已經變更：{ $names }。
choose-machine-move-default = { $count ->
        [one] { $machine } 會完成已開始的工作。
       *[other] { $machine } 會完成已開始的工作。
    }
choose-machine-moves = { $count ->
        [one] 將移動的儲存庫：{ $repositories }。
       *[other] 將移動的儲存庫：{ $repositories }。
    }
