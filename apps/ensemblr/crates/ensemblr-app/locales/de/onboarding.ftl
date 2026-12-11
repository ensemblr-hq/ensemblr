## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = Willkommen bei Ensemblr
onboarding-title-harness = Agenten wählen
onboarding-title-forge = { $forge ->
    [github] GitHub einrichten
    [gitlab] GitLab einrichten
   *[other] GitHub und GitLab einrichten
}
onboarding-title-linear = Linear verbinden
onboarding-title-ready = Bereit zum Start

# The sentence under a step's title.
onboarding-line-welcome = Jeder Agent arbeitet in einem eigenen Workspace. Wie möchten Sie beginnen?
onboarding-line-harness = Ensemblr steuert die Agentenprogramme, die Sie schon nutzen. Ein installiertes und angemeldetes genügt.
onboarding-line-forge = { $forge ->
    [github] Ensemblr nutzt git und gh, um Ihre Repositories zu klonen und aus einem Workspace Pull Requests zu öffnen. Beide müssen installiert und gh angemeldet sein.
    [gitlab] Ensemblr nutzt git und glab, um Ihre Repositories zu klonen und aus einem Workspace Merge-Requests zu öffnen. Beide müssen installiert und glab angemeldet sein.
   *[other] Ensemblr nutzt git, gh und glab, um Ihre Repositories zu klonen und aus einem Workspace Pull- und Merge-Requests zu öffnen. Alle müssen installiert und angemeldet sein.
}
# The forge step's question, over its choice.
onboarding-forge-label = Wo liegen Ihre Repositories?
# The forge step's choices: the forge to set up. "Both" sets up GitHub and GitLab.
# Same as English.
onboarding-forge-github = GitHub
# Same as English.
onboarding-forge-gitlab = GitLab
onboarding-forge-both = Beide
onboarding-line-linear = Optional. Agenten können das Issue lesen, an dem sie arbeiten, und es weiterschieben.
onboarding-line-ready = Das ist eingerichtet. Alles lässt sich später in den Einstellungen ändern.

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = Schritt { $number } von { $of }

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = { $resolved } von { $of } bereit
# A start card's title. $forge is the forge picked on the forge step: github, gitlab, or other when none or both.
onboarding-start-forge = { $forge ->
    [github] GitHub-Projekt öffnen
    [gitlab] GitLab-Projekt öffnen
   *[other] Gehostetes Projekt öffnen
}

# A start card's title.
onboarding-start-folder = Projekt öffnen
onboarding-start-new = Schnellstart

# The line under a start card's title.
onboarding-start-line-github = Eines Ihrer Repositories oder ein beliebiges per URL klonen.
onboarding-start-line-folder = Ein Checkout, der schon auf diesem Computer liegt, wird dort genutzt.
onboarding-start-line-new = Ein neues privates Repository, das für Sie angelegt wird.
# Ready's primary button for the start picked. $forge is the forge picked on the forge step: github, gitlab, or other when both.
onboarding-perform-forge = { $forge ->
    [github] GitHub-Projekt öffnen
    [gitlab] GitLab-Projekt öffnen
   *[other] Projekt klonen
}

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
# Why Continue is off on the forge step. $forge is the forge picked: github, gitlab, or other when both.
onboarding-blocked-forge = { $forge ->
    [github] Installieren Sie zuerst git und gh und melden Sie sich bei GitHub an.
    [gitlab] Installieren Sie zuerst git und glab und melden Sie sich bei GitLab an.
   *[other] Installieren Sie zuerst git, gh und glab und melden Sie sich bei GitHub und GitLab an.
}

# An agent card's pill: what its check says; keep it short.
onboarding-state-pending = Nicht geprüft
onboarding-state-running = Prüfe…
onboarding-state-passed = Bereit

# What an agent card says when its program isn't there.
onboarding-no-program = Nicht im PATH gefunden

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
onboarding-summary-forge = { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] GitHub und GitLab
}
# Same as English.
onboarding-summary-linear = Linear

# A resolved step in Ready's summary; $harness names the agent that is ready.
onboarding-done-harness = { $harness } ist bereit.
# Forge step resolved, in Ready's summary.
onboarding-done-forge = Angemeldet.
# Linear step resolved, in Ready's summary.
onboarding-done-linear = Verbunden.
# Any other step resolved, in Ready's summary.
onboarding-done-other = Eingerichtet.

# Ready's title while no agent can start yet.
onboarding-almost-ready = Fast bereit

# What a missing step costs, in Ready's summary.
onboarding-consequence-agents = Kein Agent startet, bis einer installiert und angemeldet ist.
onboarding-consequence-pull-requests = { $forge ->
    [github] Pull Requests funktionieren erst nach der GitHub-Anmeldung.
    [gitlab] Merge-Requests funktionieren erst nach der GitLab-Anmeldung.
   *[other] Pull- und Merge-Requests funktionieren erst nach der Anmeldung bei GitHub und GitLab.
}
onboarding-consequence-issues = Workspaces verknüpfen sich nicht mit Linear-Issues.

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = Öffnen

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = Wählen Sie in den Einstellungen einen Secret-Speicher, bevor Sie Linear verbinden.
