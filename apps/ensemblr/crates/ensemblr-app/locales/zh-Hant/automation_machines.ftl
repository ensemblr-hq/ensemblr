## Every word about the one Machine that runs a Fleet's automations (ADR 0276): Repository → Scripts, Settings → Environments, the dialogs and the notices.

# The section of Repository → Scripts.
automation-machines-title = 自動化在哪裡執行

# Opens the Fleet section of Settings.
automation-machines-change = 變更

# Opens the Fleet section while no Machine is chosen.
automation-machines-choose = 選擇裝置

# Over the rows. $machine is the selected Machine.
automation-machines-line-runs = 所有儲存庫的自動化都在 { $machine } 上執行。

# Over the rows while the selected Machine waits. $machine is that one, $stopping the names it waits for, $count how many.
automation-machines-line-moving = { $count ->
    [one] { $stopping } 停止後，自動化會移到 { $machine }。那裡已開始的工作會執行到結束。
   *[other] { $stopping } 停止後，自動化會移到 { $machine }。那裡已開始的工作會執行到結束。
}

# Over the rows while nothing is chosen.
automation-machines-line-none = 尚未選擇裝置，因此不會執行任何自動化。

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = 需要更新

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = 無法連線

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = 連線中

# A row's pill: the selected Machine lacks the repository.
automation-machines-state-no-repository = 沒有儲存庫

# A row's pill: the Machine finishes its work before another takes over.
automation-machines-state-stopping = 正在停止

# A row's pill: the selected Machine waits for another to stop.
automation-machines-state-waiting = 等待中

# A row's pill: the selected Machine hasn't asked its Fleet yet.
automation-machines-state-checking = 檢查中

# Under a row of another version.
automation-machines-note-older = 在更新之前，它仍可能執行在那裡開啟的項目。

# Under the selected Machine's row while it can't be reached.
automation-machines-note-nothing-runs = 在它恢復連線之前，不會執行任何項目。

# Under an unreachable Machine that hasn't stopped. $machine is the selected one.
automation-machines-note-waits = { $machine } 正在等待它。

# Under the selected Machine's row when it lacks the repository.
automation-machines-note-no-repository = 它上面沒有這個儲存庫。在那裡建立一個 Workspace 即可複製。

# Under a row that is stopping. $machine takes over.
automation-machines-note-stopping = 它不再開始新工作。它的工作結束後，由 { $machine } 接手。

# Under the selected Machine's row while it waits. $stopping are the names.
automation-machines-note-waiting = 正在等待 { $stopping } 停止。

# Under the selected Machine's row just after it started or woke.
automation-machines-note-checking = 它會先詢問裝置群組，然後開始。

# Under a Machine reached over SSH only.
automation-machines-outside = 不在你的裝置群組中：無論選擇哪部裝置，它都會執行在那裡開啟的項目。

# Over the pane of a Machine outside the Fleet. $machine is it, $selected the selected Machine.
automation-machines-outside-selected = { $machine } 不在你的裝置群組中，因此可能與 { $selected } 執行相同的自動化。

# The same while nothing is selected. $machine is it.
automation-machines-outside-alone = { $machine } 不在你的裝置群組中，因此會自行執行你在此開啟的項目。

# A Machine lacks a tracker account. $tracker is Linear or Kaneo.
automation-machines-lacks-tracker = 那裡未登入 { $tracker }。請在「設定」的「整合」中連接。

# A Machine lacks a forge sign-in. $forge is GitHub or GitLab; the command follows.
automation-machines-lacks-forge = 需要登入 { $forge } 才能領取 issue。

# The label of a Machine's limit picker.
automation-machines-limit-label = 同時

# The limit picker's first choice.
automation-machines-limit-as-set = 依設定

# What the first choice means.
automation-machines-limit-as-set-detail = 以各儲存庫的設定為準

# Under the rows.
automation-machines-limit-hint = 同時：一部裝置在一個儲存庫中同時處理的 issue 數量。適用於該裝置上的所有儲存庫，不會修改任何檔案。

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = 無法連線至 { $machine }。
automation-machines-held-connecting = 正在連線至 { $machine }。

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = { $machine } 上沒有這個儲存庫。

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = { $machine } 需要更新。

# The notice shown once after the upgrade.
automation-machines-notice = 你的自動化已停止：裝置群組現在只在一部裝置上執行它們。

# The notice's button.
automation-machines-notice-button = 選擇裝置

# In "Copy settings to…".
automation-machines-copy-note = 哪些自動化已開啟、由哪部裝置執行，維持不變。

# The Fleet's card.
runs-on-title = 自動化執行於

# Under it.
runs-on-body = 只有這部裝置為所有儲存庫執行自動化並領取 issue。它關機時，不會執行任何項目。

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
runs-on-give-up = 它不會回來了

# An alert about a member on another version. $machine is it.
runs-on-older = { $machine } 執行的是另一個版本的 Ensemblr，仍可能執行在那裡開啟的項目。更新後此規則才對它生效。

# Opens the four limits.
runs-on-limits = 此選擇的限制

# A limit of the one-Machine rule.
runs-on-limit-removed = 你移除或放棄的裝置，在得知此事之前仍會啟動新的執行。它已經啟動的工作會執行到結束。

# A limit of the one-Machine rule.
runs-on-limit-apart = 尚未相遇的裝置各自執行，相遇時會把正在執行的做完。在彼此無法連線的裝置上做出的兩次選擇，在相遇之前可能同時執行。

# A limit of the one-Machine rule.
runs-on-limit-again = 切換之後，再次就緒的 issue，或你在舊裝置上繼續的 Session，可能導致第二次啟動。

# A limit of the one-Machine rule.
runs-on-limit-backup = 從舊備份還原的裝置，在連上裝置群組之前可能以為自己仍被選中。

# The question's title. $machine is the one given up on.
give-up-title = { $machine } 不會回來了嗎？

# Its body. $selected stops waiting for $machine.
give-up-body = { $selected } 將不再等待它。如果 { $machine } 仍在某處開著，在重新連上裝置群組之前，它也可能啟動自動化。它已經啟動的工作會執行到結束。
give-up-body-alone = 你的裝置群組將不再等待它。如果 { $machine } 仍在某處開著，在重新連上裝置群組之前，它也可能啟動自動化。它已經啟動的工作會執行到結束。

# Its button.
give-up-ok = 不再等待它

# Members that can't be reached now. $machines are their names.
give-up-unreachable = 現在無法連線至 { $machines }，它稍後才會得知。在此期間請勿在那裡選擇其他裝置。

# Added to the removal of the selected Machine. $machine is it.
give-up-remove-selected = 自動化正在它上面執行，在你選擇另一部裝置之前會停止。如果 { $machine } 仍在某處開著，在重新連上裝置群組之前，它可能繼續啟動自動化。它已經啟動的工作會執行到結束。

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = 要在 { $machine } 上執行自動化嗎？

# Its first sentence on a move. $machine runs them now.
choose-machine-move = { $machine } 會先停止。那裡已開始的工作會執行到結束。

# Its first sentence on a first choice.
choose-machine-first = 此後，裝置群組中的其他裝置不再執行自動化。

# Over the list of automations.
choose-machine-turn-on = 在那裡開啟

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = 標記為 { $marker } 的 issue

# Repositories the chosen Machine doesn't have. $machine is it, $repositories their names.
choose-machine-missing = { $machine } 上沒有：{ $repositories }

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
