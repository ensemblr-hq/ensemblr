## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = Bienvenue dans Ensemblr
onboarding-title-harness = Choisir un agent
onboarding-title-forge = { $forge ->
    [github] Configurer GitHub
    [gitlab] Configurer GitLab
   *[other] Configurer GitHub et GitLab
}
onboarding-title-linear = Connecter Linear
onboarding-title-ready = Prêt à démarrer

# The sentence under a step's title.
onboarding-line-welcome = Chaque agent travaille dans son propre espace de travail. Comment voulez-vous commencer ?
onboarding-line-harness = Ensemblr pilote les agents que vous utilisez déjà. Un seul, installé et connecté, suffit.
onboarding-line-forge = { $forge ->
    [github] Ensemblr utilise git et gh pour cloner vos dépôts et ouvrir des pull request depuis un espace de travail. Installez les deux outils et connectez-vous avec gh.
    [gitlab] Ensemblr utilise git et glab pour cloner vos dépôts et ouvrir des demandes de fusion depuis un espace de travail. Installez les deux outils et connectez-vous avec glab.
   *[other] Ensemblr utilise git, gh et glab pour cloner vos dépôts et ouvrir des pull request et des demandes de fusion depuis un espace de travail. Installez-les et connectez-vous.
}
# The forge step's question, over its choice.
onboarding-forge-label = Où se trouvent vos dépôts ?
# The forge step's choices: the forge to set up. "Both" sets up GitHub and GitLab.
# Same as English.
onboarding-forge-github = GitHub
# Same as English.
onboarding-forge-gitlab = GitLab
onboarding-forge-both = Les deux
onboarding-line-linear = Facultatif. Les agents peuvent lire le ticket sur lequel ils travaillent et le faire avancer.
onboarding-line-ready = Voici ce qui est configuré. Vous pourrez tout modifier plus tard dans les réglages.

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = Étape { $number } sur { $of }

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = { $resolved } sur { $of } prêtes
# A start card's title. $forge is the forge picked on the forge step: github, gitlab, or other when none or both.
onboarding-start-forge = { $forge ->
    [github] Ouvrir un projet GitHub
    [gitlab] Ouvrir un projet GitLab
   *[other] Ouvrir un projet hébergé
}

# A start card's title.
onboarding-start-folder = Ouvrir un projet
onboarding-start-new = Démarrage rapide

# The line under a start card's title.
onboarding-start-line-github = Clonez l'un de vos dépôts, ou n'importe lequel avec son URL.
onboarding-start-line-folder = Une copie déjà présente sur cet ordinateur, utilisée là où elle est.
onboarding-start-line-new = Un nouveau dépôt privé, créé pour vous.
# Ready's primary button for the start picked. $forge is the forge picked on the forge step: github, gitlab, or other when both.
onboarding-perform-forge = { $forge ->
    [github] Ouvrir un projet GitHub
    [gitlab] Ouvrir un projet GitLab
   *[other] Cloner un projet
}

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
# Why Continue is off on the forge step. $forge is the forge picked: github, gitlab, or other when both.
onboarding-blocked-forge = { $forge ->
    [github] Installez d'abord git et gh, et connectez-vous à GitHub.
    [gitlab] Installez d'abord git et glab, et connectez-vous à GitLab.
   *[other] Installez d'abord git, gh et glab, et connectez-vous à GitHub et à GitLab.
}

# An agent card's pill: what its check says; keep it short.
onboarding-state-pending = Pas encore vérifié
onboarding-state-running = Vérification…
onboarding-state-passed = Prêt

# What an agent card says when its program isn't there.
onboarding-no-program = Introuvable dans le PATH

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
onboarding-summary-forge = { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] GitHub et GitLab
}
# Same as English.
onboarding-summary-linear = Linear

# A resolved step in Ready's summary; $harness names the agent that is ready.
onboarding-done-harness = { $harness } est prêt.
# Forge step resolved, in Ready's summary.
onboarding-done-forge = Connecté.
# Linear step resolved, in Ready's summary.
onboarding-done-linear = Connecté.
# Any other step resolved, in Ready's summary.
onboarding-done-other = Configuré.

# Ready's title while no agent can start yet.
onboarding-almost-ready = Presque prêt

# What a missing step costs, in Ready's summary.
onboarding-consequence-agents = Aucun agent ne peut démarrer tant qu'aucun n'est installé et connecté.
onboarding-consequence-pull-requests = { $forge ->
    [github] Les pull request ne fonctionneront pas tant que GitHub n'est pas connecté.
    [gitlab] Les demandes de fusion ne fonctionneront pas tant que GitLab n'est pas connecté.
   *[other] Les pull request et les demandes de fusion ne fonctionneront pas tant que GitHub et GitLab ne sont pas connectés.
}
onboarding-consequence-issues = Les espaces de travail ne seront pas liés aux tickets Linear.

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = Ouvrir

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = Choisissez un stockage des secrets dans les réglages avant de connecter Linear.
