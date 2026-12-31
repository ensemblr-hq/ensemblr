## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = Ti diamo il benvenuto in Ensemblr
onboarding-title-harness = Scegli un agente
onboarding-title-forge = Collega una piattaforma Git
onboarding-title-linear = Tracker
onboarding-title-ready = Tutto pronto

# The sentence under a step's title.
onboarding-line-welcome = Ogni agente lavora nel proprio spazio di lavoro. Come vuoi iniziare?
onboarding-line-harness = Ensemblr gestisce i programmi per agenti che già usi. Ne basta uno installato e con l’accesso effettuato.
onboarding-line-forge = Ensemblr usa git, più gh per GitHub o glab per GitLab, per clonare i tuoi repository e aprire pull request o richieste di merge da uno spazio di lavoro. Basta una piattaforma installata e con l’accesso effettuato.
onboarding-line-linear = Collega Linear o Kaneo per lavorare sulle issue. Puoi farlo più tardi.
onboarding-line-ready = Ecco cosa è configurato. Puoi modificare tutto in seguito nelle impostazioni.

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = Passo { $number } di { $of }

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = { $resolved } su { $of } pronti
# A start card's title.
onboarding-start-remote = Clona un progetto

onboarding-start-folder = Apri un progetto
onboarding-start-new = Avvio rapido
# The line under a start card's title.
onboarding-start-line-remote = Da GitHub, GitLab o qualsiasi URL git.

onboarding-start-line-folder = Usa un checkout già presente su questo computer, nella sua posizione attuale.
onboarding-start-line-new = Un nuovo repository privato, creato per te.
# Ready's primary button for the start picked.
onboarding-perform-remote = Clona un progetto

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
# Why Continue is off on the forge step.
onboarding-blocked-forge = Installa prima git, poi gh o glab, e accedi.

# An agent card's pill: what its check says; keep it short.
onboarding-state-pending = Non ancora controllato
onboarding-state-running = Controllo in corso…
onboarding-state-passed = Pronto

# What an agent card says when its program isn't there.
onboarding-no-program = Assente dal PATH

# A line on Muse Code's card. Settings and Harnesses are the names of the window and its pane.
onboarding-muse-training = Con un abbonamento, Meta può usare ciò che invii per l’addestramento. Puoi disattivarlo in Impostazioni, Harness.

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
onboarding-summary-forge = Una piattaforma Git
# Same as English.
onboarding-summary-linear = Tracker

# A resolved step in Ready's summary; $harness names the agent that is ready.
onboarding-done-harness = { $harness } è pronto.
# Forge step resolved, in Ready's summary. $forge is the forge that is ready: github, gitlab, or other when both.
onboarding-done-forge = { $forge ->
    [github] GitHub è pronto.
    [gitlab] GitLab è pronto.
   *[other] GitHub e GitLab sono pronti.
}
# Linear step resolved, in Ready's summary.
onboarding-done-linear = Connesso.
# Any other step resolved, in Ready's summary.
onboarding-done-other = Configurato.

# Ready's title while no agent can start yet.
onboarding-almost-ready = Quasi pronto

# What a missing step costs, in Ready's summary.
onboarding-consequence-agents = Nessun agente può avviarsi finché non ne hai uno installato e con l’accesso effettuato.
onboarding-consequence-pull-requests = Le pull request e le richieste di merge non funzioneranno finché gh o glab non sono installati e con l’accesso effettuato.
onboarding-consequence-issues = Gli spazi di lavoro non saranno collegati alle issue Linear o Kaneo.

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = Apri

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = Nelle impostazioni, scegli dove salvare i segreti prima di collegare Linear.

# The forge step's button that opens a forge the user doesn't use, to set it up on purpose. $forge is github, gitlab or other.
onboarding-forge-set-up-too = { $forge ->
    [github] Configura anche GitHub
    [gitlab] Configura anche GitLab
   *[other] Configura anche un altro provider
}
