## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = Willkommen bei Ensemblr
onboarding-title-harness = Agenten wählen
onboarding-title-forge = Git-Hoster verbinden
onboarding-title-linear = Tracker
onboarding-title-ready = Bereit zum Start

# The sentence under a step's title.
onboarding-line-welcome = Jeder Agent arbeitet in einem eigenen Workspace. Wie möchten Sie beginnen?
onboarding-line-harness = Ensemblr steuert die Agentenprogramme, die Sie schon nutzen. Ein installiertes und angemeldetes genügt.
onboarding-line-forge = Ensemblr nutzt git sowie gh für GitHub oder glab für GitLab, um Ihre Repositories zu klonen und aus einem Workspace Pull- oder Merge-Requests zu öffnen. Ein installierter und angemeldeter Git-Hoster genügt.
onboarding-line-linear = Linear oder Kaneo für Issues verbinden. Das geht auch später.
onboarding-line-ready = Das ist eingerichtet. Alles lässt sich später in den Einstellungen ändern.

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = Schritt { $number } von { $of }

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = { $resolved } von { $of } bereit
# A start card's title.
onboarding-start-remote = Projekt klonen

# A start card's title.
onboarding-start-folder = Projekt öffnen
onboarding-start-new = Schnellstart
# The line under a start card's title.
onboarding-start-line-remote = Von GitHub, GitLab oder einer beliebigen Git-URL.

onboarding-start-line-folder = Ein Checkout, der schon auf diesem Computer liegt, wird dort genutzt.
onboarding-start-line-new = Ein neues privates Repository, das für Sie angelegt wird.
# Ready's primary button for the start picked.
onboarding-perform-remote = Projekt klonen

# Ready's primary button for the start picked.
onboarding-perform-folder = Ordner öffnen
onboarding-perform-new = Projekt erstellen

# Ready's primary button when no start was picked: finishes the wizard.
onboarding-open-ensemblr = Ensemblr öffnen

# Footer button: goes back a step.
onboarding-back = Zurück
# Footer button: defers a step.
onboarding-later = Später
# Footer button: runs the checks again.
onboarding-check-again = Erneut prüfen
# Footer button: goes on.
onboarding-continue = Weiter
# Welcome's one way out: finishes the wizard at once, leaving every step. Settings opens it again.
onboarding-skip = Vorerst überspringen

# Why Continue is off on the agent step. Sits beside "Do this later".
onboarding-blocked-harness = Richten Sie zuerst einen Agenten ein.
# Why Continue is off on the forge step.
onboarding-blocked-forge = Installieren Sie zuerst git, dann gh oder glab, und melden Sie sich an.

# An agent card's pill: what its check says; keep it short.
onboarding-state-pending = Nicht geprüft
onboarding-state-running = Prüfe…
onboarding-state-passed = Bereit

# What an agent card says when its program isn't there.
onboarding-no-program = Nicht im PATH gefunden

# A line on Muse Code's card. Settings and Harnesses are the names of the window and its pane.
onboarding-muse-training = Mit einem Abo darf Meta mit dem trainieren, was Sie senden. Ausschalten lässt sich das in den Einstellungen unter Harnesses.

# A fix's button; keep it short. Copy puts a command on the clipboard.
onboarding-fix-copy = Kopieren
onboarding-fix-open-guide = Anleitung öffnen
onboarding-fix-open-settings = Einstellungen öffnen
onboarding-fix-open-file = Datei öffnen

# Linear's row name on its step.
# Same as English.
onboarding-linear = Linear
# What a disconnected Linear row says.
onboarding-linear-later = Jetzt verbinden oder später in den Einstellungen.
# Linear, connected.
onboarding-connected = Verbunden
# Linear, not connected.
onboarding-not-connected = Nicht verbunden

# A gated step's name in Ready's summary.
onboarding-summary-harness = Ein Agent
onboarding-summary-forge = Ein Git-Hoster
# Same as English.
onboarding-summary-linear = Tracker

# A resolved step in Ready's summary; $harness names the agent that is ready.
onboarding-done-harness = { $harness } ist bereit.
# Forge step resolved, in Ready's summary. $forge is the forge that is ready: github, gitlab, or other when both.
onboarding-done-forge = { $forge ->
    [github] GitHub ist bereit.
    [gitlab] GitLab ist bereit.
   *[other] GitHub und GitLab sind bereit.
}
# Linear step resolved, in Ready's summary.
onboarding-done-linear = Verbunden.
# Any other step resolved, in Ready's summary.
onboarding-done-other = Eingerichtet.

# Ready's title while no agent can start yet.
onboarding-almost-ready = Fast bereit

# What a missing step costs, in Ready's summary.
onboarding-consequence-agents = Kein Agent startet, bis einer installiert und angemeldet ist.
onboarding-consequence-pull-requests = Pull- und Merge-Requests funktionieren erst, wenn gh oder glab installiert und angemeldet ist.
onboarding-consequence-issues = Workspaces werden nicht mit Linear- oder Kaneo-Issues verknüpft.

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = Öffnen

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = Wählen Sie in den Einstellungen einen Secret-Speicher, bevor Sie Linear verbinden.

# The forge step's button that opens a forge the user doesn't use, to set it up on purpose. $forge is github, gitlab or other.
onboarding-forge-set-up-too = { $forge ->
    [github] GitHub auch einrichten
    [gitlab] GitLab auch einrichten
   *[other] Weiteren Anbieter auch einrichten
}
