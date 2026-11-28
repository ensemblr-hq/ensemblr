## What an agent's tools did, in the present and past tense, as the timeline and the permission card say it.

## The verbs of a tool call's line. Each pair is the present tense while it runs, then the past once it is done; the line goes on with what it acted on.

# A tool call's verb while a file is being read.
tools-verb-reading = Ανάγνωση
# A tool call's verb once a file was read.
tools-verb-read = Διαβάστηκε
# A tool call's verb while a file is being created.
tools-verb-creating = Δημιουργία
# A tool call's verb once a file was created.
tools-verb-created = Δημιουργήθηκε
# A tool call's verb while a file is being changed.
tools-verb-changing = Αλλαγή
# A tool call's verb once a file was changed.
tools-verb-changed = Άλλαξε
# A tool call's verb while file names are being matched; the pattern follows.
tools-verb-looking-for = Αναζήτηση ονομάτων:
# A tool call's verb once file names were matched; the pattern follows.
tools-verb-looked-for = Αναζητήθηκαν ονόματα:
# A tool call's verb while text is being searched for; the pattern follows.
tools-verb-searching-for = Αναζήτηση κειμένου:
# A tool call's verb once text was searched for; the pattern follows.
tools-verb-searched-for = Αναζητήθηκε κείμενο:
# A tool call's verb while the web is being searched; the query follows.
tools-verb-searching-web-for = Αναζήτηση στον ιστό:
# A tool call's verb once the web was searched; the query follows.
tools-verb-searched-web-for = Έγινε αναζήτηση στον ιστό για:
# A tool call's whole line while the task list is being updated.
tools-verb-updating-task-list = Ενημέρωση της λίστας εργασιών
# A tool call's whole line once the task list was updated.
tools-verb-updated-task-list = Ενημερώθηκε η λίστα εργασιών
# A tool call's verb while a skill is in use; the skill's name follows.
tools-verb-using-skill = Χρήση της δεξιότητας
# A tool call's verb once a skill was used; the skill's name follows.
tools-verb-used-skill = Χρησιμοποιήθηκε η δεξιότητα
# A tool call's verb while the agent asks a helper; the helper's task follows.
tools-verb-asking-helper = Ερώτηση σε βοηθό:
# A tool call's verb once the agent asked a helper; the helper's task follows.
tools-verb-asked-helper = Ρώτησε έναν βοηθό:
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

## An MCP tool's line; the query or the tool's name follows.

# A connected app's search, while it runs. $server is the app's name.
tools-mcp-searching = Αναζήτηση στο { $server }:
# A connected app's search, once it ran. $server is the app's name.
tools-mcp-searched = Έγινε αναζήτηση στο { $server }:
# A connected app's tool, while it runs. $server is the app's name.
tools-mcp-using = Χρήση του { $server }:
# A connected app's tool, once it ran. $server is the app's name.
tools-mcp-used = Χρησιμοποιήθηκε το { $server }:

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
