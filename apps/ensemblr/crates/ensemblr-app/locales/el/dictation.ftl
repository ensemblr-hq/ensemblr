## Dictation: what each trouble says, and the speech model's row in Settings, Integrations.

# Trouble: no microphone found. Says what to do.
dictation-trouble-no-microphone = Δεν υπάρχει διαθέσιμο μικρόφωνο. Συνδέστε ένα ή επιλέξτε συσκευή εισόδου στις ρυθμίσεις ήχου και δοκιμάστε ξανά.

# Trouble on Linux: PipeWire can't be reached. Keep "PipeWire", the audio server's name.
dictation-trouble-audio-server = Δεν ήταν δυνατή η σύνδεση με το PipeWire. Η υπαγόρευση ηχογραφεί μέσω του PipeWire· ελέγξτε ότι εκτελείται στη συνεδρία σύνδεσής σας.

# Trouble: the recording ended on its own.
dictation-trouble-microphone-stopped = Η εγγραφή σταμάτησε. Ελέγξτε ότι το μικρόφωνο είναι ακόμη συνδεδεμένο και δοκιμάστε ξανά.

# Trouble: the daemon didn't answer.
dictation-trouble-unreachable = Το daemon του Ensemblr δεν απάντησε, γι' αυτό η εγγραφή δεν μεταγράφηκε. Δοκιμάστε ξανά.

# Problem: dictation can't run on this computer.
dictation-problem-unsupported = Η υπαγόρευση δεν είναι διαθέσιμη σε αυτόν τον υπολογιστή.

# Problem: the processor lacks AVX2, a CPU instruction set. Keep "AVX2".
dictation-problem-unsupported-processor = Η υπαγόρευση απαιτεί επεξεργαστή με AVX2, τον οποίο αυτός δεν έχει. Κάθε επεξεργαστής Intel Core και AMD Ryzen από το 2015 και μετά τον έχει.

# Problem: the speech model isn't downloaded.
dictation-problem-model-missing = Το μοντέλο ομιλίας δεν έχει ληφθεί ακόμη.

# Problem: the downloaded speech model can't be loaded.
dictation-problem-model-unreadable = Δεν ήταν δυνατή η φόρτωση του μοντέλου ομιλίας. Κατεβάστε το ξανά για να το αντικαταστήσετε.

# Problem: the download failed. The row under it already says the download resumes.
dictation-problem-network = Δεν ήταν δυνατή η λήψη του μοντέλου ομιλίας. Ελέγξτε τη σύνδεσή σας και δοκιμάστε ξανά.

# Problem: the download arrived damaged and was deleted.
dictation-problem-damaged = Το μοντέλο ομιλίας που λήφθηκε αλλοιώθηκε στη διαδρομή, γι' αυτό διαγράφηκε. Δοκιμάστε ξανά τη λήψη.

# Problem: the model couldn't be written to disk.
dictation-problem-storage = Δεν ήταν δυνατή η εγγραφή του μοντέλου ομιλίας στον φάκελο δεδομένων του Ensemblr. Ελέγξτε ότι υπάρχει χώρος στον δίσκο.

# Problem: transcription failed.
dictation-problem-transcription = Δεν ήταν δυνατή η μεταγραφή της εγγραφής. Δοκιμάστε ξανά.

# Problem: the recording held no speech.
dictation-problem-nothing-heard = Δεν ακούστηκε τίποτα. Ελέγξτε ότι έχει επιλεγεί το σωστό μικρόφωνο και ότι δεν είναι σε σίγαση.

# Problem: the recording couldn't be read.
dictation-problem-bad-audio = Δεν ήταν δυνατή η ανάγνωση της εγγραφής. Δοκιμάστε ξανά.

# The speech model's row's label.
dictation-model = Μοντέλο ομιλίας

# The row's line when the model isn't downloaded. { $size } is a size such as "78 MB". "Whisper" is the model's name.
dictation-model-missing = Whisper base, αγγλικά, { $size }. Λαμβάνεται μία φορά και μετατρέπει την ομιλία σε κείμενο σε αυτόν τον υπολογιστή· ο ήχος δεν φεύγει ποτέ από αυτόν.

# The row's line while a download stopped part way. { $progress } is such as "12 of 78 MB".
dictation-model-partial = Μερική λήψη, { $progress }. Η λήψη συνεχίζεται από το σημείο όπου σταμάτησε.

# The row's line while it downloads. { $progress } is such as "12 of 78 MB".
dictation-model-downloading = Λήψη… { $progress }

# The row's line once the model is in place. { $size } is a size such as "78 MB".
dictation-model-ready = Έχει ληφθεί, { $size }. Η υπαγόρευση λειτουργεί χωρίς σύνδεση σε αυτόν τον υπολογιστή.

# The row's line while the daemon hasn't said.
dictation-checking = Έλεγχος του μοντέλου ομιλίας…

# Button: downloads the model.
dictation-download = Λήψη

# Button: resumes a download that stopped.
dictation-resume = Συνέχιση

# Button: stops the download.
dictation-cancel = Άκυρο

# Button: deletes the model.
dictation-remove = Αφαίρεση

# Button: tries the download again.
dictation-try-again = Νέα προσπάθεια

# The tooltip on Remove.
dictation-remove-tip = Διαγραφή του μοντέλου ομιλίας από αυτόν τον υπολογιστή

# The voice button's way out after the speech model came down damaged.
dictation-download-again = Λήψη ξανά
