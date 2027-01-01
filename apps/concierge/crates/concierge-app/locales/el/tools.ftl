## What an agent's tools did, in the present and past tense, as the timeline and the permission card say it.

## A tool call's line. Each pair is the present tense while it runs, then the past once it is done. $target is what the call acted on; its place in the line is the language's own.

# A tool call's whole line while a file is being read. $target is the file's name.
tools-reading = Ανάγνωση { $target }
# A tool call's whole line once a file was read. $target is the file's name.
tools-read = Διαβάστηκε { $target }
# A tool call's whole line while a file is being created. $target is the file's name.
tools-creating = Δημιουργία { $target }
# A tool call's whole line once a file was created. $target is the file's name.
tools-created = Δημιουργήθηκε { $target }
# A tool call's whole line while a file is being changed. $target is the file's name.
tools-changing = Αλλαγή { $target }
# A tool call's whole line once a file was changed. $target is the file's name.
tools-changed = Άλλαξε { $target }
# A tool call's whole line while file names are being matched. $target is the pattern.
tools-looking-for = Αναζήτηση ονομάτων: { $target }
# A tool call's whole line once file names were matched. $target is the pattern.
tools-looked-for = Αναζητήθηκαν ονόματα: { $target }
# A tool call's whole line while text is being searched for. $target is the pattern.
tools-searching-for = Αναζήτηση κειμένου: { $target }
# A tool call's whole line once text was searched for. $target is the pattern.
tools-searched-for = Αναζητήθηκε κείμενο: { $target }
# A tool call's whole line while the web is being searched. $target is the query.
tools-searching-web-for = Αναζήτηση στον ιστό: { $target }
# A tool call's whole line once the web was searched. $target is the query.
tools-searched-web-for = Έγινε αναζήτηση στον ιστό: { $target }
# A tool call's whole line while the task list is being updated.
tools-verb-updating-task-list = Ενημέρωση της λίστας εργασιών
# A tool call's whole line once the task list was updated.
tools-verb-updated-task-list = Ενημερώθηκε η λίστα εργασιών
# A tool call's whole line while a skill is in use; $target is the skill's name.
tools-using-skill = Χρήση της δεξιότητας { $target }
# A tool call's whole line once a skill was used; $target is the skill's name.
tools-used-skill = Χρησιμοποιήθηκε η δεξιότητα { $target }
# A tool call's whole line while the agent asks a helper; $target is the helper's task.
tools-asking-helper = Ερώτηση σε βοηθό: { $target }
# A tool call's whole line once the agent asked a helper; $target is the helper's task.
tools-asked-helper = Ρώτησε έναν βοηθό: { $target }
# Claude waits for the Subagents it started; the line has no target.
tools-waiting-for-subagents = Αναμονή για υποπράκτορες
tools-waited-for-subagents = Περίμενε τους υποπράκτορες
# Claude stops a Subagent it started.
tools-stopping-subagent = Διακοπή υποπράκτορα
tools-stopped-subagent = Διέκοψε έναν υποπράκτορα
# Claude lists the agents, such as Codex, that it can start as Subagents.
tools-listing-agents = Έλεγχος των διαθέσιμων πρακτόρων
tools-listed-agents = Έλεγξε τους διαθέσιμους πράκτορες
# The working row, while a Subagent is being started.
tools-under-way-subagent = Εκκίνηση υποπράκτορα
# A search pattern shown in quotes. $text is the pattern.
tools-quoted = «{ $text }»

## What the working row says a tool is doing.

# The working row while a shell command runs.
tools-under-way-command = Εκτέλεση εντολής
# The working row while a file is read.
tools-under-way-read = Ανάγνωση αρχείου
# The working row while a file is created.
tools-under-way-write = Δημιουργία αρχείου
# The working row while a file is changed.
tools-under-way-edit = Αλλαγή αρχείου
# The working row while files are searched.
tools-under-way-search-files = Αναζήτηση στα αρχεία σας
# The working row while the web is searched.
tools-under-way-search-web = Αναζήτηση στον ιστό
# The working row while a web page is read.
tools-under-way-fetch = Ανάγνωση ιστοσελίδας
# The working row while the task list is updated.
tools-under-way-task-list = Ενημέρωση της λίστας εργασιών
# The working row while a connected app's tool runs. $server is the app's name, such as Gmail.
tools-under-way-server = Χρήση του { $server }
# The working row while a tool with no special words runs. $tool is its name.
tools-under-way-tool = Εκτέλεση του { $tool }

## An MCP tool's line. $target is the query, or the tool's name.

# A connected app's search, while it runs. $server is the app's name, $target the query or the tool.
tools-mcp-searching = Αναζήτηση στο { $server }: { $target }
# A connected app's search, once it ran. $server is the app's name, $target the query or the tool.
tools-mcp-searched = Έγινε αναζήτηση στο { $server }: { $target }
# A connected app's tool, while it runs. $server is the app's name, $target the query or the tool.
tools-mcp-using = Χρήση του { $server }: { $target }
# A connected app's tool, once it ran. $server is the app's name, $target the query or the tool.
tools-mcp-used = Χρησιμοποιήθηκε το { $server }: { $target }

## The panel heading over a turn's questions.

# The heading when the user answered none of the questions. $total is how many were asked.
tools-questions-unanswered = { $total ->
    [one] Αφήσατε αναπάντητη { $total } ερώτηση
   *[other] Αφήσατε αναπάντητες { $total } ερωτήσεις
}
# The heading when the user answered all of them. $total is how many were asked.
tools-questions-answered-all = { $total ->
    [one] Απαντήσατε σε { $total } ερώτηση
   *[other] Απαντήσατε σε { $total } ερωτήσεις
}
# The heading when the user answered some of them. $answered is how many, $total how many were asked.
tools-questions-answered-some = { $total ->
    [one] Απαντήσατε σε { $answered } από { $total } ερώτηση
   *[other] Απαντήσατε σε { $answered } από { $total } ερωτήσεις
}
