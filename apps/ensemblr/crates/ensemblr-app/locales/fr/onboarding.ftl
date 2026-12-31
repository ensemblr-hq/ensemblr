## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = Bienvenue dans Ensemblr
onboarding-title-harness = Choisir un agent
onboarding-title-forge = Connecter une forge
onboarding-title-linear = Outils de suivi
onboarding-title-ready = Prêt à démarrer

# The sentence under a step's title.
onboarding-line-welcome = Chaque agent travaille dans son propre espace de travail. Comment voulez-vous commencer ?
onboarding-line-harness = Ensemblr pilote les agents que vous utilisez déjà. Un seul, installé et connecté, suffit.
onboarding-line-forge = Ensemblr utilise git, ainsi que gh pour GitHub ou glab pour GitLab, pour cloner vos dépôts et ouvrir des pull requests ou des demandes de fusion depuis un espace de travail. Une forge installée et connectée suffit.
onboarding-line-linear = Connectez Linear ou Kaneo pour travailler sur les issues. Vous pourrez le faire plus tard.
onboarding-line-ready = Voici ce qui est configuré. Vous pourrez tout modifier plus tard dans les réglages.

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = Étape { $number } sur { $of }

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = { $resolved } sur { $of } prêtes
# A start card's title.
onboarding-start-remote = Cloner un projet

# A start card's title.
onboarding-start-folder = Ouvrir un projet
onboarding-start-new = Démarrage rapide
# The line under a start card's title.
onboarding-start-line-remote = Depuis GitHub, GitLab ou n'importe quelle URL git.

onboarding-start-line-folder = Une copie déjà présente sur cet ordinateur, utilisée là où elle est.
onboarding-start-line-new = Un nouveau dépôt privé, créé pour vous.
# Ready's primary button for the start picked.
onboarding-perform-remote = Cloner un projet

# Ready's primary button for the start picked.
onboarding-perform-folder = Ouvrir un dossier
onboarding-perform-new = Créer un projet

# Ready's primary button when no start was picked: finishes the wizard.
onboarding-open-ensemblr = Ouvrir Ensemblr

# Footer button: goes back a step.
onboarding-back = Retour
# Footer button: defers a step.
onboarding-later = Plus tard
# Footer button: runs the checks again.
onboarding-check-again = Vérifier à nouveau
# Footer button: goes on.
onboarding-continue = Continuer
# Welcome's one way out: finishes the wizard at once, leaving every step. Settings opens it again.
onboarding-skip = Passer pour l'instant

# Why Continue is off on the agent step. Sits beside "Do this later".
onboarding-blocked-harness = Préparez d'abord un agent.
# Why Continue is off on the forge step.
onboarding-blocked-forge = Installez d'abord git, puis gh ou glab, et connectez-vous.

# An agent card's pill: what its check says; keep it short.
onboarding-state-pending = Pas encore vérifié
onboarding-state-running = Vérification…
onboarding-state-passed = Prêt

# What an agent card says when its program isn't there.
onboarding-no-program = Introuvable dans le PATH

# A line on Muse Code's card. Settings and Harnesses are the names of the window and its pane.
onboarding-muse-training = Avec un abonnement, Meta peut entraîner ses modèles avec ce que vous envoyez. Vous pouvez désactiver cela dans les réglages, sous Harnais.

# A fix's button; keep it short. Copy puts a command on the clipboard.
onboarding-fix-copy = Copier
onboarding-fix-open-guide = Ouvrir le guide
onboarding-fix-open-settings = Ouvrir les réglages
onboarding-fix-open-file = Ouvrir le fichier

# Linear's row name on its step.
# Same as English.
onboarding-linear = Linear
# What a disconnected Linear row says.
onboarding-linear-later = Connectez-le maintenant, ou plus tard dans les réglages.
# Linear, connected.
onboarding-connected = Connecté
# Linear, not connected.
onboarding-not-connected = Non connecté

# A gated step's name in Ready's summary.
onboarding-summary-harness = Un agent
onboarding-summary-forge = Une forge
# Same as English.
onboarding-summary-linear = Outils de suivi

# A resolved step in Ready's summary; $harness names the agent that is ready.
onboarding-done-harness = { $harness } est prêt.
# Forge step resolved, in Ready's summary. $forge is the forge that is ready: github, gitlab, or other when both.
onboarding-done-forge = { $forge ->
    [github] GitHub est prêt.
    [gitlab] GitLab est prêt.
   *[other] GitHub et GitLab sont prêts.
}
# Linear step resolved, in Ready's summary.
onboarding-done-linear = Connecté.
# Any other step resolved, in Ready's summary.
onboarding-done-other = Configuré.

# Ready's title while no agent can start yet.
onboarding-almost-ready = Presque prêt

# What a missing step costs, in Ready's summary.
onboarding-consequence-agents = Aucun agent ne peut démarrer tant qu'aucun n'est installé et connecté.
onboarding-consequence-pull-requests = Les pull requests et les demandes de fusion ne fonctionneront pas tant que gh ou glab n'est pas installé et connecté.
onboarding-consequence-issues = Les espaces de travail ne seront pas liés aux issues Linear ou Kaneo.

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = Ouvrir

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = Choisissez un stockage des secrets dans les réglages avant de connecter Linear.

# The forge step's button that opens a forge the user doesn't use, to set it up on purpose. $forge is github, gitlab or other.
onboarding-forge-set-up-too = { $forge ->
    [github] Configurer aussi GitHub
    [gitlab] Configurer aussi GitLab
   *[other] Configurer aussi un autre hébergeur
}
