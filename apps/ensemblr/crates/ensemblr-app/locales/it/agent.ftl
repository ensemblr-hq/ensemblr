## Phase 11's words (ADR 0115): the commands' labels and what each `agent` failure code says, the lead's; Builder A's words for the toggles, the review bar, the Plan card and the queue's panel are in `modes`, Builder C's for chips, the linked row, the checkpoint picker and the restore dialog in `files`.

# What a phase 11 command is called in every menu. Case: toggle-plan-mode.
agent-label-toggle-plan-mode = Modalità piano
# What a phase 11 command is called in every menu. Case: toggle-afk-mode.
# Same as English.
agent-label-toggle-afk-mode = AFK
# What a phase 11 command is called in every menu. Case: approve-plan.
agent-label-approve-plan = Approva il piano
# What a phase 11 command is called in every menu. Case: refine-plan.
agent-label-refine-plan = Perfeziona il piano
# What a phase 11 command is called in every menu. Case: hand-off-plan.
agent-label-hand-off-plan = Passa il piano…
# What a phase 11 command is called in every menu. Case: open-plan.
agent-label-open-plan = Apri il piano
# What a phase 11 command is called in every menu. Case: restore-checkpoint.
agent-label-restore-checkpoint = Torna a un punto di ripristino…
# What a phase 11 command is called in every menu. Case: attach-folder.
agent-label-attach-folder = Allega cartella…
# What a phase 11 command is called in every menu. Case: link-directory.
agent-label-link-directory = Collega directory…
# What a phase 11 command is called in every menu. Case: show-compute-queue.
agent-label-show-compute-queue = Mostra la coda di calcolo
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-review-pending.
agent-failure-plan-tool-disconnected = La modalità Piano non è disponibile perché il Harness non è collegato allo strumento di pianificazione di Ensemblr. Ricollegalo e riprova.
agent-failure-plan-review-pending = Un piano attende la tua revisione. Prima approvalo, perfezionalo o passalo a un’altra chat.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: not-planning.
agent-failure-not-planning = Questa chat non è in modalità piano.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: no-pending-plan.
agent-failure-no-pending-plan = Nessun piano da rivedere.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-plan-too-long = Il piano supera il limite di { $limit } caratteri.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-write-failed.
agent-failure-plan-write-failed = Impossibile salvare il piano. Rimane salvata l’ultima versione.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-not-found.
agent-failure-checkpoint-not-found = Il punto di ripristino è stato eliminato o non è mai stato salvato.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-turns-running = { $running ->
        [one] { $running } agente è al lavoro in questo spazio di lavoro. Aspetta che finisca o fermalo.
       *[other] { $running } agenti sono al lavoro in questo spazio di lavoro. Aspetta che finiscano o fermali.
    }
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-failed.
agent-failure-checkpoint-failed = Impossibile leggere o applicare il punto di ripristino.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-linked-directory-not-absolute = Impossibile collegare { $path }. Serve un percorso assoluto.
# A directory the user tried to link: nothing exists at the path.
agent-failure-linked-directory-missing = Impossibile collegare { $path }. Il percorso non esiste.
# A directory the user tried to link: the path is a file.
agent-failure-linked-directory-not-directory = Impossibile collegare { $path }. Il percorso non è una cartella.
# A directory the user tried to link: the path is the filesystem root.
agent-failure-linked-directory-root = Impossibile collegare { $path }. Il percorso corrisponde all’intero disco.
# A directory the user tried to link: it is inside the Workspace the agent already reads.
agent-failure-linked-directory-inside-workspace = Impossibile collegare { $path }. Si trova in questo spazio di lavoro, che l’agente legge già.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-too-many-linked-directories = Puoi collegare al massimo { $limit } directory a una chat.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: unknown-job.
agent-failure-unknown-job = Il processo ha già lasciato la coda.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-connector-locked = Impossibile configurare { $server } in questa sessione.
