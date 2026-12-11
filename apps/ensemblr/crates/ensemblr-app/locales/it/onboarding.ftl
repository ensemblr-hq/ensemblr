## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = Ti diamo il benvenuto in Ensemblr
onboarding-title-harness = Scegli un agente
onboarding-title-forge = { $forge ->
    [github] Configura GitHub
    [gitlab] Configura GitLab
   *[other] Configura GitHub e GitLab
}
onboarding-title-linear = Collega Linear
onboarding-title-ready = Tutto pronto

# The sentence under a step's title.
onboarding-line-welcome = Ogni agente lavora nel proprio spazio di lavoro. Come vuoi iniziare?
onboarding-line-harness = Ensemblr gestisce i programmi per agenti che già usi. Ne basta uno installato e con l’accesso effettuato.
onboarding-line-forge = { $forge ->
    [github] Ensemblr usa git e gh per clonare i tuoi repository e aprire pull request da uno spazio di lavoro. Devono essere installati entrambi e in gh devi aver effettuato l’accesso.
    [gitlab] Ensemblr usa git e glab per clonare i tuoi repository e aprire richieste di merge da uno spazio di lavoro. Devono essere installati entrambi e in glab devi aver effettuato l’accesso.
   *[other] Ensemblr usa git, gh e glab per clonare i tuoi repository e aprire pull request e richieste di merge da uno spazio di lavoro. Devono essere installati e con l’accesso effettuato.
}
# The forge step's question, over its choice.
onboarding-forge-label = Dove si trovano i tuoi repository?
# The forge step's choices: the forge to set up. "Both" sets up GitHub and GitLab.
# Same as English.
onboarding-forge-github = GitHub
# Same as English.
onboarding-forge-gitlab = GitLab
onboarding-forge-both = Entrambi
onboarding-line-linear = Facoltativo. Gli agenti possono leggere la issue su cui lavorano e farla avanzare.
onboarding-line-ready = Ecco cosa è configurato. Puoi modificare tutto in seguito nelle impostazioni.

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = Passo { $number } di { $of }

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = { $resolved } su { $of } pronti
# A start card's title. $forge is the forge picked on the forge step: github, gitlab, or other when none or both.
onboarding-start-forge = { $forge ->
    [github] Apri un progetto GitHub
    [gitlab] Apri un progetto GitLab
   *[other] Apri un progetto ospitato
}

onboarding-start-folder = Apri un progetto
onboarding-start-new = Avvio rapido

# The line under a start card's title.
onboarding-start-line-github = Clona uno dei tuoi repository, o qualsiasi altro dal suo URL.
onboarding-start-line-folder = Usa un checkout già presente su questo computer, nella sua posizione attuale.
onboarding-start-line-new = Un nuovo repository privato, creato per te.
# Ready's primary button for the start picked. $forge is the forge picked on the forge step: github, gitlab, or other when both.
onboarding-perform-forge = { $forge ->
    [github] Apri un progetto GitHub
    [gitlab] Apri un progetto GitLab
   *[other] Clona un progetto
}

onboarding-perform-folder = Apri una cartella
onboarding-perform-new = Crea un progetto

# Ready's primary button when no start was picked: finishes the wizard.
onboarding-open-ensemblr = Apri Ensemblr

# Footer button: goes back a step.
onboarding-back = Indietro
# Footer button: defers a step.
onboarding-later = Più tardi
# Footer button: runs the checks again.
onboarding-check-again = Controlla di nuovo
# Footer button: goes on.
onboarding-continue = Continua
# Welcome's one way out: finishes the wizard at once, leaving every step. Settings opens it again.
onboarding-skip = Salta per ora

# Why Continue is off on the agent step. Sits beside "Do this later".
onboarding-blocked-harness = Prepara prima un agente.
# Why Continue is off on the forge step. $forge is the forge picked: github, gitlab, or other when both.
onboarding-blocked-forge = { $forge ->
    [github] Installa git e gh e accedi prima a GitHub.
    [gitlab] Installa git e glab e accedi prima a GitLab.
   *[other] Installa git, gh e glab e accedi prima a GitHub e GitLab.
}

# An agent card's pill: what its check says; keep it short.
onboarding-state-pending = Non ancora controllato
onboarding-state-running = Controllo in corso…
onboarding-state-passed = Pronto

# What an agent card says when its program isn't there.
onboarding-no-program = Assente dal PATH

# A fix's button; keep it short. Copy puts a command on the clipboard.
onboarding-fix-copy = Copia
onboarding-fix-open-guide = Apri guida
onboarding-fix-open-settings = Apri impostazioni
onboarding-fix-open-file = Apri file

# Linear's row name on its step.
# Same as English.
onboarding-linear = Linear
# What a disconnected Linear row says.
onboarding-linear-later = Collega ora o più tardi dalle impostazioni.
# Linear, connected.
onboarding-connected = Connesso
# Linear, not connected.
onboarding-not-connected = Non connesso

# A gated step's name in Ready's summary.
onboarding-summary-harness = Un agente
onboarding-summary-forge = { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] GitHub e GitLab
}
# Same as English.
onboarding-summary-linear = Linear

# A resolved step in Ready's summary; $harness names the agent that is ready.
onboarding-done-harness = { $harness } è pronto.
# Forge step resolved, in Ready's summary.
onboarding-done-forge = Accesso effettuato.
# Linear step resolved, in Ready's summary.
onboarding-done-linear = Connesso.
# Any other step resolved, in Ready's summary.
onboarding-done-other = Configurato.

# Ready's title while no agent can start yet.
onboarding-almost-ready = Quasi pronto

# What a missing step costs, in Ready's summary.
onboarding-consequence-agents = Nessun agente può avviarsi finché non ne hai uno installato e con l’accesso effettuato.
onboarding-consequence-pull-requests = { $forge ->
    [github] Le pull request non funzioneranno finché non accedi a GitHub.
    [gitlab] Le richieste di merge non funzioneranno finché non accedi a GitLab.
   *[other] Le pull request e le richieste di merge non funzioneranno finché non accedi a GitHub e GitLab.
}
onboarding-consequence-issues = Gli spazi di lavoro non potranno collegarsi alle issue di Linear.

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = Apri

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = Nelle impostazioni, scegli dove salvare i segreti prima di collegare Linear.
