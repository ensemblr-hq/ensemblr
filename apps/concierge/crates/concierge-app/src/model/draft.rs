//! A composer's draft as plain data: the text, the cursor and the
//! Attachments the user left in a composer without sending them, kept per
//! Task so switching Task and coming back finds them again (ADR 0043).
//!
//! The drafts live in the UI process, in `AppState`, and every composer
//! saves its own after each change. The Main window's composer and the
//! Quick panel find the same draft for the same Task.

use std::collections::HashMap;
use std::path::PathBuf;

use concierge_core::TaskId;

use crate::model::composer::Edit;

/// Whose draft it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum DraftFor {
    /// The composer of a Task that exists.
    Task(TaskId),
    /// The Quick panel's box before its first question makes the Chat.
    NewChat,
}

/// What a composer holds and hasn't sent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Draft {
    text: String,
    /// A byte offset into `text`, on a character boundary.
    cursor: usize,
    files: Vec<PathBuf>,
}

impl Draft {
    /// The draft of `text` with the cursor at `cursor`, moved back onto the
    /// text when it lies past its end or inside a character.
    pub(crate) fn new(text: String, cursor: usize, files: Vec<PathBuf>) -> Self {
        let mut cursor = cursor.min(text.len());
        while !text.is_char_boundary(cursor) {
            cursor -= 1;
        }
        Self {
            text,
            cursor,
            files,
        }
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    pub(crate) const fn cursor(&self) -> usize {
        self.cursor
    }

    pub(crate) fn files(&self) -> &[PathBuf] {
        &self.files
    }

    /// Whether there is nothing in it worth keeping.
    pub(crate) fn is_empty(&self) -> bool {
        self.text.trim().is_empty() && self.files.is_empty()
    }
}

/// `added` after `current`, a blank line between them, with the cursor at
/// the end: how a Share goes into a field that already holds a draft.
pub(crate) fn appended(current: &str, added: &str) -> Edit {
    let text = if current.trim().is_empty() {
        added.to_owned()
    } else if added.is_empty() {
        current.to_owned()
    } else {
        format!("{}\n\n{added}", current.trim_end())
    };
    Edit {
        cursor: text.len(),
        text,
    }
}

/// Copies a field's `text` and `cursor` into `held` and `at`, the copy a
/// composer keeps of them, and says whether either changed.
pub(crate) fn took_edit(held: &mut String, at: &mut usize, text: &str, cursor: usize) -> bool {
    if held == text && *at == cursor {
        return false;
    }
    text.clone_into(held);
    *at = cursor;
    true
}

/// Every composer's draft, by whose it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Drafts {
    drafts: HashMap<DraftFor, Draft>,
}

impl Drafts {
    /// The draft `owner`'s composer left, if any.
    pub(crate) fn get(&self, owner: DraftFor) -> Option<&Draft> {
        self.drafts.get(&owner)
    }

    /// Every draft's files.
    pub(crate) fn files(&self) -> impl Iterator<Item = &PathBuf> {
        self.drafts.values().flat_map(Draft::files)
    }

    /// Keeps `draft` as `owner`'s, in place of the one before. An empty
    /// draft, such as the box after a message went out, leaves nothing.
    pub(crate) fn save(&mut self, owner: DraftFor, draft: Draft) {
        if draft.is_empty() {
            self.drafts.remove(&owner);
        } else {
            self.drafts.insert(owner, draft);
        }
    }

    /// Puts a message the daemon refused back into `owner`'s draft: its
    /// `text`, with the cursor at the end, and its `files` ahead of the
    /// Attachments added since it went. A draft that already holds text
    /// keeps it, since that is the field the message was sent from, still
    /// open, or what the user wrote after, so the message isn't doubled.
    pub(crate) fn give_back(&mut self, owner: DraftFor, text: String, files: Vec<PathBuf>) {
        let current = self.drafts.remove(&owner).unwrap_or_default();
        let added: Vec<PathBuf> = current
            .files
            .into_iter()
            .filter(|path| !files.contains(path))
            .collect();
        let kept = [files, added].concat();
        let draft = if current.text.trim().is_empty() {
            let cursor = text.len();
            Draft::new(text, cursor, kept)
        } else {
            Draft::new(current.text, current.cursor, kept)
        };
        self.save(owner, draft);
    }

    /// Puts a message the daemon refused into `owner`'s draft after what it
    /// holds, as a Share goes in: `text` after a blank line, the cursor at
    /// the end, and `files` after the Attachments there, each once. For a
    /// message no field holds any more, so nothing in the draft is it.
    pub(crate) fn add_back(&mut self, owner: DraftFor, text: &str, files: Vec<PathBuf>) {
        let current = self.drafts.remove(&owner).unwrap_or_default();
        let joined = appended(&current.text, text);
        let added: Vec<PathBuf> = files
            .into_iter()
            .filter(|path| !current.files.contains(path))
            .collect();
        let kept = [current.files, added].concat();
        self.save(owner, Draft::new(joined.text, joined.cursor, kept));
    }

    /// Lets go of `task`'s draft, once the Task is deleted.
    pub(crate) fn forget(&mut self, task: TaskId) {
        self.drafts.remove(&DraftFor::Task(task));
    }

    /// Lets go of the drafts of every Task `exists` doesn't know, as when
    /// one was deleted while the daemon was out of reach. The new Chat's
    /// draft stays.
    pub(crate) fn keep_tasks(&mut self, exists: impl Fn(TaskId) -> bool) {
        self.drafts.retain(|owner, _| match owner {
            DraftFor::Task(task) => exists(*task),
            DraftFor::NewChat => true,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_is_taken_only_when_the_text_or_the_cursor_moved() {
        let mut held = String::from("hi");
        let mut at = 2;

        assert!(!took_edit(&mut held, &mut at, "hi", 2));
        assert!(took_edit(&mut held, &mut at, "hi", 1));
        assert_eq!((held.as_str(), at), ("hi", 1));
        assert!(took_edit(&mut held, &mut at, "hey", 3));
        assert_eq!((held.as_str(), at), ("hey", 3));
    }

    fn task(n: u8) -> DraftFor {
        DraftFor::Task(
            format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
                .parse()
                .unwrap(),
        )
    }

    #[test]
    fn a_cursor_past_the_end_or_inside_a_character_lands_on_the_text() {
        assert_eq!(Draft::new("abc".to_owned(), 9, Vec::new()).cursor(), 3);
        // "é" takes bytes 1 and 2.
        assert_eq!(Draft::new("hé!".to_owned(), 2, Vec::new()).cursor(), 1);
        assert_eq!(Draft::new("hé!".to_owned(), 3, Vec::new()).cursor(), 3);
    }

    #[test]
    fn whitespace_without_files_is_an_empty_draft_but_a_file_alone_is_not() {
        assert!(Draft::new(" \n".to_owned(), 0, Vec::new()).is_empty());
        assert!(!Draft::new(String::new(), 0, vec![PathBuf::from("/tmp/a")]).is_empty());
        assert!(!Draft::new("hi".to_owned(), 0, Vec::new()).is_empty());
    }

    #[test]
    fn each_task_keeps_its_own_draft() {
        let mut drafts = Drafts::default();
        let one = Draft::new("one".to_owned(), 1, Vec::new());
        let two = Draft::new("two".to_owned(), 3, vec![PathBuf::from("/tmp/b")]);

        drafts.save(task(1), one.clone());
        drafts.save(task(2), two.clone());
        drafts.save(
            DraftFor::NewChat,
            Draft::new("chat".to_owned(), 4, Vec::new()),
        );

        assert_eq!(drafts.get(task(1)), Some(&one));
        assert_eq!(drafts.get(task(2)), Some(&two));
        assert_eq!(drafts.get(DraftFor::NewChat).map(Draft::text), Some("chat"));
        assert_eq!(drafts.get(task(3)), None);
    }

    #[test]
    fn saving_an_empty_draft_clears_the_one_before() {
        let mut drafts = Drafts::default();
        drafts.save(task(1), Draft::new("sent soon".to_owned(), 0, Vec::new()));

        drafts.save(task(1), Draft::default());

        assert_eq!(drafts.get(task(1)), None);
    }

    #[test]
    fn a_refused_message_comes_back_ahead_of_the_attachments_added_since() {
        let mut drafts = Drafts::default();
        // What the composer saved while the message was on its way.
        drafts.save(
            task(1),
            Draft::new(String::new(), 0, vec![PathBuf::from("/tmp/later")]),
        );

        drafts.give_back(
            task(1),
            "Plan my week".to_owned(),
            vec![PathBuf::from("/tmp/sent"), PathBuf::from("/tmp/later")],
        );

        assert_eq!(
            drafts.get(task(1)),
            Some(&Draft::new(
                "Plan my week".to_owned(),
                12,
                vec![PathBuf::from("/tmp/sent"), PathBuf::from("/tmp/later")],
            ))
        );
    }

    #[test]
    fn a_refused_message_leaves_a_draft_that_already_holds_text_as_it_is() {
        let mut drafts = Drafts::default();
        drafts.save(
            task(1),
            Draft::new("Plan my week".to_owned(), 4, Vec::new()),
        );

        drafts.give_back(task(1), "Plan my week".to_owned(), Vec::new());

        assert_eq!(
            drafts.get(task(1)),
            Some(&Draft::new("Plan my week".to_owned(), 4, Vec::new()))
        );
    }

    #[test]
    fn a_deleted_tasks_draft_is_forgotten_and_the_others_stay() {
        let mut drafts = Drafts::default();
        drafts.save(task(1), Draft::new("one".to_owned(), 0, Vec::new()));
        drafts.save(task(2), Draft::new("two".to_owned(), 0, Vec::new()));
        let DraftFor::Task(deleted) = task(1) else {
            unreachable!("task() names a Task")
        };

        drafts.forget(deleted);

        assert_eq!(drafts.get(task(1)), None);
        assert_eq!(drafts.get(task(2)).map(Draft::text), Some("two"));
    }

    #[test]
    fn drafts_of_tasks_the_daemon_no_longer_lists_go_and_the_new_chats_stays() {
        let mut drafts = Drafts::default();
        drafts.save(task(1), Draft::new("one".to_owned(), 0, Vec::new()));
        drafts.save(task(2), Draft::new("two".to_owned(), 0, Vec::new()));
        drafts.save(
            DraftFor::NewChat,
            Draft::new("chat".to_owned(), 0, Vec::new()),
        );

        drafts.keep_tasks(|id| task(2) == DraftFor::Task(id));

        assert_eq!(drafts.get(task(1)), None);
        assert_eq!(drafts.get(task(2)).map(Draft::text), Some("two"));
        assert_eq!(drafts.get(DraftFor::NewChat).map(Draft::text), Some("chat"));
    }

    #[test]
    fn shared_text_goes_after_a_draft_with_a_blank_line_and_the_cursor_at_its_end() {
        let edit = appended("Look at this:  \n", "shared words");
        assert_eq!(edit.text, "Look at this:\n\nshared words");
        assert_eq!(edit.cursor, edit.text.len());
    }

    #[test]
    fn shared_text_fills_an_empty_field_and_nothing_shared_leaves_the_draft() {
        assert_eq!(appended("  ", "words").text, "words");
        let kept = appended("draft", "");
        assert_eq!(kept.text, "draft");
        assert_eq!(kept.cursor, 5);
    }
}
