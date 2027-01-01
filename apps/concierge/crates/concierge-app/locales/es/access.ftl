## Access levels, Grants, Approval modes and permission prompts. Access level and Grant names (Sandboxed, Folder access, Home access, Full access, Browser control, Computer use) are glossary terms and arrive as variables.

# The title of the question that comes first when a pick would start Never ask.
access-never-ask-title = ¿Usar «No preguntar nunca»?

# What the question before Never ask says.
access-never-ask-detail =
    Con «No preguntar nunca», el agente puede eliminar archivos definitivamente sin pedir permiso, incluso en una automatización sin supervisión. El nivel de acceso sigue limitando su alcance.

# The button that goes ahead with Never ask. The other button is Cancel.
access-never-ask-confirm = Usar «No preguntar nunca»

# The Access level picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-change-note = Un nivel más bajo detiene a { $agent } en esta tarea al instante; uno más alto espera a que termine el turno. Tu próximo mensaje lo reinicia con el nuevo nivel.

# The Grant picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-grant-change-note = Desactivar una autorización detiene a { $agent } en esta tarea al instante; activar una espera a que termine el turno. Tu próximo mensaje lo reinicia.

# Why something that widens a Task's reach can't be chosen while a Task uses the computer: its pointer could choose it.
access-held-back = Esta opción no está disponible mientras una tarea use tu equipo.

# A Grant below its floor, when the floor is the top level. $level is an Access level name.
access-grant-needs-top = Requiere { $level }.

# A Grant below its floor, when a higher level also works. $level is an Access level name.
access-grant-needs-higher = Requiere { $level } o superior.

# A Grant only Claude Code can use, in a Task on another agent.
access-grant-needs-claude-code = Requiere Claude Code.
# What the Browser control Grant does. $agent is the agent's name.
access-grant-browser = { $agent } usa tu navegador con la sesión iniciada.

# What the Computer use Grant does. $agent is the agent's name.
access-grant-computer = { $agent } ve la pantalla y controla el ratón y el teclado cuando le das permiso en cada turno.

# What the Sandboxed Access level allows. "Scratch", "Project" and "Memory" are glossary terms.
access-level-sandboxed = Solo archivos de la carpeta de trabajo privada de la tarea, y del directorio y la memoria de su proyecto.

# What the Folder access level allows.
access-level-folder = Terminal aislada y acceso a las carpetas adjuntas.

# What the Home access level allows.
access-level-home = Acceso a tu carpeta personal, salvo a los secretos, y a la red sin restricciones.

# What the Full access level allows.
access-level-full = Actúa en tu nombre sin aislamiento.

# An Access level's description followed by the Grant it would switch off. $note is the description, $grants the Grant names.
access-switches-off = { $note } Desactiva { $grants }.

# An Access level's description followed by the reason it can't be chosen. $note is the description, $reason the reason.
# Same as English.
access-level-held-back = { $note } { $reason }

# Two or more names joined into one list. $rest is the earlier names, $last the final one.
access-list-and = { $rest } y { $last }

# The Grants button's label with no Grant on.
access-grants-none = Sin autorizaciones

# The Grants button's label with several Grants on. $count is how many.
access-grants-many = { $count } autorizaciones

# The history line when Grants changed but none is named.
access-grants-changed = Se actualizaron las autorizaciones.

# The history line when Grants were switched on. $names is the Grant names.
access-grants-on = Se activaron: { $names }.

# The history line when Grants were switched off. $names is the Grant names.
access-grants-off = Se desactivaron: { $names }.

# The history line when some Grants were switched on and others off.
access-grants-on-off = Se activaron { $on } y se desactivaron { $off }.

# The Task header's one button: Access level and Approval mode. Keep it short.
# Same as English.
access-reach = { $level } · { $approval }

# The Task header's one button with at least one Grant on. Keep it short.
# Same as English.
access-reach-grants = { $level } · { $approval } · { $grants }

# The reach menu's row that opens the Access levels. Keep it short.
access-row-level = Nivel de acceso: { $level }

# The reach menu's row that opens the Approval modes. Keep it short.
access-row-approval = Modo de aprobación: { $approval }

# The reach menu's row that opens the Grants, with none on. Keep it short.
access-row-grants-none = Autorizaciones: ninguna

# The reach menu's row that opens the Grants, with one on. Keep it short.
access-row-grants-one = Autorizaciones: { $grant }

# The reach menu's row that opens the Grants, with several on. Keep it short.
access-row-grants-many = Autorizaciones activas: { $count }

# A permission prompt's sentence when the agent wants to run a command. $agent is the agent's name.
access-asked-bash = { $agent } quiere ejecutar un comando

# A permission prompt's sentence when the agent wants to read a file.
access-asked-read = { $agent } quiere leer un archivo

# A permission prompt's sentence when the agent wants to write a file.
access-asked-write = { $agent } quiere escribir un archivo

# A permission prompt's sentence when the agent wants to change a file.
access-asked-edit = { $agent } quiere cambiar un archivo

# A permission prompt's sentence when the agent wants to search the user's files.
access-asked-search-files = { $agent } quiere buscar en tus archivos

# A permission prompt's sentence when the agent wants to open a web page.
access-asked-web-fetch = { $agent } quiere abrir una página web

# A permission prompt's sentence when the agent wants to search the web.
access-asked-web-search = { $agent } quiere buscar en la web

# A permission prompt's sentence for a tool with no everyday words. $shown is the tool's name.
access-asked-other = { $agent } quiere usar { $shown }

# Over a permission prompt or Questions: the Subagent that asks, by its Harness, such as "Codex".
access-asker = Subagente en { $harness }
# As above, with a few words on its work, such as "Check the totals".
access-asker-at-work = Subagente en { $harness }: { $description }

# The third answer on a permanent-delete prompt in Auto, when the scope is too long for the button.
access-allow-for-task = Permitir durante el resto de esta tarea

# The third answer's button when it names its scope. $what is the program or tool; keep it short.
access-allow-every = Permitir cualquier «{ $what }» en esta tarea

# The third answer's tooltip. $deleter is the deleting program or tool.
access-allow-every-note = Permite cualquier operación posterior de tipo «{ $deleter }» en esta tarea sin pedir permiso.

# How a permission prompt ended: allowed once.
access-outcome-allowed = Permitido

# How a permission prompt ended: allowed for the rest of the Task. $deleter is the program or tool.
access-outcome-allowed-for-task-named = Se permitió «{ $deleter }» durante el resto de esta tarea

# How a permission prompt ended: allowed for the rest of the Task, with no program named.
access-outcome-allowed-for-task = Permitido durante el resto de esta tarea

# How a permission prompt ended: denied.
access-outcome-denied = Denegado

# How a permission prompt ended: withdrawn.
access-outcome-withdrawn = Retirado

# An Approval mode's name: Ask. Keep it short.
access-mode-ask = Preguntar

# An Approval mode's name: Auto. Keep it short.
access-mode-auto = Automático

# An Approval mode's name: Never ask. Keep it short.
access-mode-never-ask = No preguntar nunca

# Why a permission prompt asks: the Task's Approval mode is Ask, so every write, shell command and outbound action needs the user's answer. Shown on the prompt and its line in the history.
access-ask-reason-approval-mode = El modo de aprobación «Preguntar» te consulta antes de cada escritura, comando de shell y acción saliente.
# Why a permission prompt asks: the action deletes files for good.
access-ask-reason-permanent-delete = Esto elimina archivos de forma permanente.
# Why a permission prompt asks: the action goes outside the Task's Access level.
access-ask-reason-outside-access-level = Esto va más allá del nivel de acceso de la tarea.
# Why a permission prompt asks: the Connector the call uses is set to Ask first.
access-ask-reason-connector-asks-first = Este conector está en «Preguntar primero».
