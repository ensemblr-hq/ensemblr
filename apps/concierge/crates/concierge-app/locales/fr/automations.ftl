## The Automation editor: its header, tabs, Trigger, Settings, Connectors and Run history, and the lines the sidebar shows for an Automation.

## Header and tabs

# The tag beside the Trigger line while the Trigger is armed. Keep it short.
automations-standing-listening = À l’écoute
# The tag while the Trigger is turned on but can't fire. Keep it short.
automations-standing-not-listening = Écoute inactive
# The tag, and the sidebar's second line, for an Automation that is turned off.
automations-disabled = Désactivée
# The editor's name field, empty.
automations-name-placeholder = Nommer cette automatisation
# The Prompt tab's editor, empty.
automations-prompt-placeholder = Que doit faire l’agent à chaque exécution ?
# The label of the switch that turns a saved Automation on and off.
automations-header-enabled = Activée
# The switch's tooltip while the Automation is on.
automations-header-enabled-tip-on = Mettre le déclencheur en pause. « Exécuter maintenant » reste possible.
# The switch's tooltip while the Automation is off.
automations-header-enabled-tip-off = Laisser le déclencheur lancer de nouveau des exécutions
# The header's button that starts a Run at once. Keep it short.
automations-header-run-now = Exécuter maintenant
# The header's Save button. Keep it short.
automations-header-save = Enregistrer
# The tooltip of the header's Delete button.
automations-header-delete-tip = Supprimer cette automatisation
# Shown in the header's line while the saved Automation has edits not yet saved.
automations-header-unsaved = Modifications non enregistrées
# The header's line after the Trigger, naming when the last Run was. $when is a span such as "2 h ago".
automations-header-last-run = Dernière exécution { $when }
# A part of the header's line that follows the Trigger, set off by a dot. $text is the part, such as the last Run or where Runs happen.
automations-header-dotted = · { $text }

automations-header-runs-every = S’exécute sur toutes les machines
automations-header-runs-on = S’exécute sur { $machines }
automations-run-now-asked = Demande d’exécution envoyée à { $machines }.
# A tab's name. Keep it short.
# Same as English.
automations-tab-prompt = Prompt
# A tab's name. Keep it short.
automations-tab-settings = Réglages
# A tab's name. Keep it short.
automations-tab-connectors = Connecteurs
# A tab's name. Keep it short.
automations-tab-runs = Exécutions

## Run now tooltips

# The Run now tooltip when this Machine isn't one of the ones that run the Automation. $machines is a list of Machine names.
automations-run-now-elsewhere = Démarrer une exécution sur { $machines }
# The Run now tooltip when the form has edits not yet saved.
automations-run-now-saved = Démarrer une exécution de la version enregistrée
# The Run now tooltip.
automations-run-now-plain = Démarrer une exécution sans attendre le déclencheur

## The header's line about the Trigger

# The header's line for a schedule: the schedule in words, then when it next runs. $words is such as "Every weekday at 09:00", $next such as "Next Run tomorrow at 09:00, in 14 h.".
automations-header-schedule = { $words }. { $next }
# The header's line for a schedule that is still empty.
automations-header-no-schedule = Pas encore de planification.
# The header's line for a schedule the daemon can't read.
automations-header-bad-schedule = Concierge ne peut pas lire cette planification.
# The header's line for a Watched Folder Trigger with no Folder chosen.
automations-header-no-folder = Pas encore de dossier à surveiller.
# The header's line for a Watched Folder Trigger. $name is the Folder's name.
automations-header-next-folder = Prochaine exécution : quand un élément de { $name } change
# The header's line for a Local webhook Trigger.
automations-header-next-webhook = Prochaine exécution : quand son webhook est appelé
# The header's line for a Login or wake Trigger.
automations-header-next-login = Prochaine exécution : à votre connexion ou au réveil de l’ordinateur
# The header's line for a Terminal command Trigger. $command is the command to type.
automations-header-next-terminal = Prochaine exécution : quand vous lancez « { $command } » dans un terminal
# The header's line for a turned-off Automation. $kind is the Trigger's kind, $off the sentence saying nothing starts.
automations-header-off = { $kind }. { $off }

## Schedules in words

# What a turned-off Automation's schedule says instead of its next Run.
automations-turned-off = Désactivée : aucune exécution ne démarre tant que vous ne l’activez pas.
# What a schedule that never matches again says.
automations-never-again = Elle ne correspond plus à aucune date à partir de maintenant.
# The next Run of a schedule. $when is such as "tomorrow at 09:00", $span such as "in 14 h".
automations-next-run-in = Prochaine exécution { $when }, { $span }.
# A time today. $time is such as "09:00".
automations-when-today = aujourd’hui à { $time }
# A time tomorrow. $time is such as "09:00".
automations-when-tomorrow = demain à { $time }
# A time on a later day. $day is a weekday or a date, such as "Monday" or "1 January 2027". $time is such as "09:00".
automations-when-day = { $day } à { $time }
# How far a time is from now, ahead. $count is a number of minutes.
automations-in-minutes = dans { $count } min
# How far a time is from now, behind. $count is a number of minutes.
automations-minutes-ago = il y a { $count } min
# How far a time is from now, ahead. $count is a number of hours.
automations-in-hours = dans { $count } h
# How far a time is from now, behind. $count is a number of hours.
automations-hours-ago = il y a { $count } h
# How far a time is from now, ahead. $count is a number of days.
automations-in-days = dans { $count } j
# How far a time is from now, behind. $count is a number of days.
automations-days-ago = il y a { $count } j
# A time less than a minute ahead.
automations-in-under-a-minute = dans moins d’une minute
# A time less than a minute behind.
automations-just-now = à l’instant

## Kinds of Trigger

# A kind of Trigger, on its button and in the Run history. Keep it short.
automations-trigger-schedule = Planification
# A kind of Trigger. Keep it short.
automations-trigger-watched-folder = Dossier surveillé
# A kind of Trigger. Keep it short.
automations-trigger-local-webhook = Webhook local
# A kind of Trigger. Keep it short.
automations-trigger-login-or-wake = Connexion ou réveil
# A kind of Trigger. Keep it short.
automations-trigger-terminal-command = Commande de terminal
# What the Run history calls a Run the user started with Run now.
automations-cause-run-now = Exécuter maintenant

## Why a form can't be saved

# The error under an empty name.
automations-error-blank-name = Donnez un nom à l’automatisation.
# The error under an empty prompt.
automations-error-blank-prompt = Écrivez ce que l’agent doit faire à chaque exécution.
# The error under an empty schedule.
automations-error-blank-schedule = Saisissez une planification, par exemple 0 9 * * MON pour les lundis à { $time }.
# The error under a schedule the app can't read. $why says what is wrong.
automations-error-bad-schedule = Concierge ne peut pas lire cette planification : { $why }.

automations-schedule-fault-blank = il est vide
automations-schedule-fault-fields = il compte { $count ->
        [one] une partie
       *[other] { $count } parties
    }, et non les cinq que sont la minute, l’heure, le jour du mois, le mois et le jour de la semaine
# The error under a Watched Folder Trigger with no Folder.
automations-error-no-watched-folder = Choisissez le dossier à surveiller.
# The error under a watched Folder that isn't a full path.
automations-error-relative-watched-folder = Le dossier surveillé demande un chemin complet, commençant par /.
# The error under the Machines row when every Machine is switched off.
automations-error-no-machines = Choisissez au moins une machine où l’exécuter.
# A field's name inside a sentence, with its article.
automations-field-name = le nom
# A field's name inside a sentence, with its article.
automations-field-prompt = le prompt
# A field's name inside a sentence, with its article.
automations-field-schedule = la planification
# A field's name inside a sentence, with its article.
automations-field-watched-folder = le dossier surveillé
# A field's name inside a sentence, with its article.
automations-field-machines = les machines
# Joins a list of field names with the last one. $rest is the earlier names joined by commas, $last the last name.
automations-join-and = { $rest } et { $last }
# The separator between the earlier names in a list.
automations-join-comma = {", "}
# What the form says over its fields when Save is refused. $fields is such as "the Prompt and the Schedule".
automations-refusal = Enregistrement impossible pour l’instant. Vérifiez { $fields }.

## The sidebar's lines and the Run history's rows

# The sidebar's line for an Automation whose Trigger can't fire. Keep it short.
automations-wont-start = Ne démarre pas seule
# The sidebar's line for an Automation in a Project. $project is the Project's name, $state the line that would show without it.
automations-summary-with-project = { $project } · { $state }
# The sidebar's line for a schedule. $when is such as "in 2 h".
automations-next-run = Prochaine exécution { $when }
# The sidebar's line for a Watched Folder Trigger. $name is the Folder's name.
automations-watching = Surveille { $name }
# What the Run history says for a Run with no title yet.
automations-untitled-run = Sans titre
# What the Run history says for a Run whose Task was deleted.
automations-task-deleted = Tâche supprimée
# What the question before deleting an Automation says goes with it.
automations-deletion-note = Son déclencheur part avec elle. Ses exécutions restent, comme tâches.
# The question before deleting an Automation. $name is its name.
automations-deletion-question = Supprimer l’automatisation « { $name } » ?
# What deleting a Task adds to its question when the Task is a Run. $automation is the Automation's name.
automations-run-deletion-note = Cette tâche est une exécution de { $automation }. L’historique des exécutions la garde, sans sa conversation.
# The Run history's detail under a Run's title. $cause is what started it, $started when.
automations-history-cause-started = { $cause } · { $started }

## Prompt tab

# The count of lines under the prompt.
automations-line-count = { $count ->
    [one] { $count } ligne
   *[other] { $count } lignes
}
# What the foot of the Prompt tab says while the prompt is open in the user's own editor.
automations-prompt-open-elsewhere = Ouvert dans votre éditeur. L’enregistrer là-bas le ramène ici.
# The button that opens the prompt in the user's Markdown app. Keep it short.
automations-prompt-open-in-editor = Ouvrir dans l’éditeur
# The tooltip of that button.
automations-prompt-open-in-editor-tip = Modifier dans votre app Markdown
# The button that turns the formatted prompt into its editor. Keep it short.
automations-prompt-edit = Modifier
# The tooltip of that button.
automations-prompt-edit-tip = Modifier son Markdown
# The button that turns the editor back into the formatted prompt. Keep it short.
automations-prompt-read = Lire
# The tooltip of that button.
automations-prompt-read-tip = Le lire mis en forme

## Settings tab: Trigger

# The Trigger section's title.
automations-trigger-title = Déclencheur
# The Trigger section's line.
automations-trigger-line = Quand cette automatisation s’exécute d’elle-même. « Exécuter maintenant » fonctionne toujours.
# The note under a Login or wake Trigger.
automations-trigger-login-note = Une exécution démarre à votre connexion, et quand cet ordinateur sort de veille.
# The hint above the cron field. The text in backticks is a cron line and stays as it is.
automations-trigger-cron-hint = Minute, heure, jour du mois, mois et jour de la semaine. `0 9 * * 1-5` correspond à chaque jour ouvré à { $time }.
# The label of the schedule field.
automations-field-schedule-label = Planification
# The button that shows or hides the cron field.
automations-schedule-advanced = Avancé : cron
# A day of the week on the schedule's picker. Keep it to three letters or fewer.
automations-day-mon = Lun
# A day of the week on the schedule's picker. Keep it short.
automations-day-tue = Mar
# A day of the week on the schedule's picker. Keep it short.
automations-day-wed = Mer
# A day of the week on the schedule's picker. Keep it short.
automations-day-thu = Jeu
# A day of the week on the schedule's picker. Keep it short.
automations-day-fri = Ven
# A day of the week on the schedule's picker. Keep it short.
automations-day-sat = Sam
# A day of the week on the schedule's picker. Keep it short.
automations-day-sun = Dim
# The word between the days and the time on the schedule's picker, as in "Mon Tue at 09:00". Keep it short.
automations-schedule-at = à
# The tooltip of the hour menu.
automations-schedule-hour = Heure
# The tooltip of the minute menu.
# Same as English.
automations-schedule-minute = Minute
# Shown instead of the picker when the schedule needs more than days and a time.
automations-schedule-cron-only = Modifiez cette planification en cron ci-dessous. Elle demande plus que des jours et une heure.
# The button that goes back to the days and time picker.
automations-schedule-simple = Choisir plutôt des jours et une heure
# The label of the watched Folder field.
automations-watched-label = Dossier surveillé
# The hint under that label.
automations-watched-hint = Une exécution démarre quand un élément de ce dossier change.
# What the field says before a Folder is chosen.
automations-watched-none = Aucun dossier choisi
# The button that changes the watched Folder.
automations-watched-change = Changer de dossier
# The button that chooses the watched Folder.
automations-watched-choose = Choisir un dossier
# The note where the webhook's URL and secret will be, while the Automation is unsaved.
automations-webhook-unsaved = Enregistrez l’automatisation pour obtenir l’URL et le secret du webhook.
# The label of the webhook's URL field.
# Same as English.
automations-webhook-url = URL
# The hint under that label.
automations-webhook-url-hint = Appelez-la depuis cet ordinateur avec POST.
# The label of the webhook's secret field.
# Same as English.
automations-webhook-secret = Secret
# The hint under that label. The text in backticks is a header and stays as it is.
automations-webhook-secret-hint = Envoyez-le sous la forme `Authorization: Bearer <secret>`. Un appel sans lui est refusé.
# The button that replaces the webhook's secret.
automations-webhook-rotate = Créer un nouveau secret
# The tooltip of that button.
automations-webhook-rotate-tip = L’ancien secret cesse de fonctionner
# The label of the terminal command field.
automations-command-label = Commande
# The hint under that label.
automations-command-hint = Lancez-la dans un terminal une fois l’automatisation enregistrée.
# The tooltip of the button that copies the webhook's URL.
automations-copy-url = Copier l’URL
# The tooltip of the button that copies the webhook's secret.
automations-copy-secret = Copier le secret
# The tooltip of the button that copies the terminal command.
automations-copy-command = Copier la commande

## Settings tab: Project, Folders, Access

# A Project's row label, and the menu's choice for no Project.
automations-where-project = Projet
# The line under that label.
automations-where-project-line = Ses instructions, sa mémoire et ses dossiers accompagnent chaque exécution.
# The Project's picker when no Project is chosen.
automations-no-project = Aucun projet
# The Folders row's label.
automations-where-folders = Dossiers
# The line under that label.
automations-where-folders-line = Chaque exécution les reçoit, en plus de ceux de son projet.
# The button that adds a Folder.
automations-add-folder = Ajouter un dossier
# The section's title.
automations-where-title = Projet et dossiers
# The section's line.
automations-where-line = Ce sur quoi travaille chaque exécution.
# A Folder chip's tooltip line for a Folder that comes from the Project. $name is the Project's name.
automations-folder-from-project = Du projet { $name }
# The tooltip of the button that takes a Folder off the Automation.
automations-remove-folder-tip = Retirer ce dossier
# The Access level row's label.
automations-access-level = Niveau d’accès
# The Approval mode row's label.
automations-approval-mode = Mode d’approbation
# The section's title.
automations-access-title = Accès
# The section's line.
automations-access-line = Jusqu’où chaque exécution peut aller, et si elle demande d’abord.
# The section's title.
automations-grants-title = Autorisations
# The section's line.
automations-grants-line = Ce que chaque exécution peut atteindre au-delà de son niveau d’accès.

## Settings tab: Account and Machines

# The Account row's label and its section's title.
automations-account-title = Compte
# The line under the Account row.
automations-account-line = Où elle se synchronise, avec ses exécutions. Une fois enregistrée, « Déplacer vers un compte » dans son menu le change.
# The Machines section's title.
# Same as English.
automations-machines-title = Machines
# The section's line.
automations-machines-line = Où le déclencheur se déclenche et où chaque exécution a lieu.
# The row of the switch that runs the Automation on every Machine.
automations-machines-every = Toutes les machines
# The line under the every-Machine switch while it is on. $machines is a list of Machine names.
automations-every-note-on = S’exécute sur { $machines }, et sur toute machine qui se connectera plus tard. Le déclencheur fonctionne indépendamment sur chaque machine.
# The line under the every-Machine switch while it is off.
automations-every-note-off = Ou seulement sur les machines activées ci-dessous. Le déclencheur fonctionne indépendamment sur chaque machine.
# The line under this Machine's name.
automations-machine-this = Cette machine.
# The line under a Machine that was picked but isn't signed in to the Account any more.
automations-machine-signed-out = N’est plus connectée au compte.

## Connectors tab

# The Connectors section's title.
automations-connectors-title = Connecteurs
# The note under a new Automation's Connectors.
automations-connectors-unsaved-note = Ils accompagnent l’automatisation quand vous l’enregistrez.

## Runs tab

# The Run history's title.
automations-history-title = Historique des exécutions
# The line under that title.
automations-history-line = Choisissez une exécution pour ouvrir sa tâche. Une exécution reste ici après la suppression de sa tâche.
# What the history says before there is a Run.
automations-history-no-runs = Pas encore d’exécution. Choisissez « Exécuter maintenant » pour essayer l’automatisation.
# What the history says when the daemon didn't give its Runs.
automations-history-runs-failed = Impossible de lire les exécutions.
# The button that reads the Runs again.
automations-history-try-again = Réessayer
# What the history says while the Automation isn't saved.
automations-history-not-saved = Les exécutions apparaissent ici une fois l’automatisation enregistrée.
# A Run's state, in the tag beside its title in the Run history.
automations-run-state-running = En cours
automations-run-state-awaiting-approval = En attente d’approbation
automations-run-state-awaiting-answer = En attente de réponse
automations-run-state-completed = Terminée
automations-run-state-failed = Échec
automations-run-state-interrupted = Interrompue

# A schedule that runs every few minutes, all day. $step is the number of minutes.
automations-words-minutes = { $step ->
    [1] Chaque minute
   *[other] Toutes les { $step } minutes
}
# A schedule that runs every few hours. $step is the number of hours, $minute the minute past the hour, $past that minute with two digits, such as "05".
automations-words-hours = { $step ->
    [1] Chaque heure
   *[other] Toutes les { $step } heures
} { $minute ->
    [0] à l’heure pile
   *[other] à la minute { $past }
}
# A schedule that runs every day. $times is the time or times as the system writes them, such as "09:00 and 17:00".
automations-words-daily = Tous les jours à { $times }
# A schedule that runs Monday to Friday. $times is such as "09:00".
automations-words-working-days = Chaque jour ouvré à { $times }
# A schedule that runs on some weekdays. $days is such as "Monday and Friday", $times such as "09:00".
automations-words-weekly = Chaque { $days } à { $times }
# A schedule that runs on one day of every month. $day is the day of the month, $times such as "09:00".
automations-words-monthly = Chaque mois, le { $day ->
    [1] 1er
   *[other] { $day }
} à { $times }
# A schedule that runs on one day of every year. $day is the day of the month, $month the month from 1 to 12, $times such as "09:00".
automations-words-yearly = Chaque année, le { $day ->
    [1] 1er
   *[other] { $day }
} { $month ->
    [1] janvier
    [2] février
    [3] mars
    [4] avril
    [5] mai
    [6] juin
    [7] juillet
    [8] août
    [9] septembre
    [10] octobre
    [11] novembre
   *[12] décembre
} à { $times }
# A schedule with no sentence of its own. $cron is its cron expression.
automations-words-custom = Planification personnalisée : { $cron }
# A weekday inside a sentence: "Every Monday", "Next Run Monday at 09:00". $day is the weekday, 0 for Sunday.
automations-weekday = { $day ->
    [1] lundi
    [2] mardi
    [3] mercredi
    [4] jeudi
    [5] vendredi
    [6] samedi
   *[0] dimanche
}
