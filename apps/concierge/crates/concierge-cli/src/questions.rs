//! Claude's Questions in the terminal: how they look, and turning what the
//! user types into replies.

use std::fmt::Write as _;

use concierge_client::{
    AnsweredQuestion, FailureKind, Question, QuestionAnswer, QuestionOption, QuestionPrompt,
    QuestionReply, plain_label,
};

use crate::render::{visible, who_asks};

/// What the terminal asks once every Question has an answer.
const REVIEW: &str = "Send these answers? [y = send, n = start over, `decline` = refuse] ";

/// Whether the daemon's refusal of an answer leaves the Questions waiting,
/// so the user can answer again: only when they no longer exist is it final.
pub(crate) fn still_waits(kind: FailureKind) -> bool {
    kind != FailureKind::UnknownQuestion
}

/// What the user types to refuse to answer.
const DECLINE: &str = "decline";

/// The Questions in full, as a list for a terminal nobody can answer on.
pub(crate) fn prompt(prompt: &QuestionPrompt, agent: &str) -> String {
    let total = prompt.questions.len();
    let (asker, agent) = who_asks(prompt.agent.as_ref(), agent);
    let mut text = format!("{asker}{agent} asks:");
    for (index, question) in prompt.questions.iter().enumerate() {
        let _infallible = write!(text, "\n{}", question_block(question, index, total));
    }
    text
}

/// What the user wrote for each Question, as the history shows it.
pub(crate) fn answered(questions: &[AnsweredQuestion], declined: bool, agent: &str) -> String {
    let mut text = format!("{agent} asked:");
    for question in questions {
        let _infallible = write!(
            text,
            "\n  [{}] {}",
            flat(&question.header),
            flat(&question.question)
        );
        let answer = match (&question.answer, declined) {
            (Some(answer), _) => format!("→ {}", flat(answer)),
            (None, true) => "→ (declined)".to_owned(),
            (None, false) => "→ (no answer)".to_owned(),
        };
        let _infallible = write!(text, "\n    {answer}");
        if let Some(notes) = &question.notes {
            let _infallible = write!(text, "\n    note: {}", flat(notes));
        }
    }
    if declined && questions.is_empty() {
        text.push_str("\n  (declined to answer)");
    }
    text
}

/// One Question with its numbered options, an "Other" choice last, and the
/// preview of every option that has one under it.
fn question_block(question: &Question, index: usize, total: usize) -> String {
    let mut text = String::new();
    if total > 1 {
        let _infallible = write!(text, "({}/{total}) ", index + 1);
    }
    let _infallible = write!(
        text,
        "[{}] {}",
        flat(&question.header),
        flat(&question.question)
    );
    for (number, option) in question.options.iter().enumerate() {
        let _infallible = write!(text, "\n  {}) {}", number + 1, option_line(option));
        let description = visible(option.description.trim());
        if !description.is_empty() {
            let _infallible = write!(text, "\n       {}", indented(&description));
        }
        if let Some(preview) = option.preview.as_deref().filter(|p| !p.trim().is_empty()) {
            for line in visible(preview.trim_end()).lines() {
                let _infallible = write!(text, "\n       │ {line}");
            }
        }
    }
    let _infallible = write!(
        text,
        "\n  {}) Other (type your answer)",
        question.options.len() + 1
    );
    text
}

/// `option` as the terminal lists it: its label, marked when Claude
/// recommends it. Returns the line.
fn option_line(option: &QuestionOption) -> String {
    let label = flat(plain_label(&option.label));
    if option.recommended {
        format!("{label} (recommended)")
    } else {
        label
    }
}

/// `text` with the lines after the first lined up under the first.
fn indented(text: &str) -> String {
    text.replace('\n', "\n       ")
}

/// `text` on one line, made [`visible`], not cut.
fn flat(text: &str) -> String {
    visible(&text.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// What a line typed for one Question means.
#[derive(Debug, PartialEq, Eq)]
enum Choice {
    /// Nothing typed: leave the Question unanswered.
    Skip,
    /// Options picked, or text for "Other".
    Reply {
        picked: Vec<String>,
        other: Option<String>,
    },
    /// "Other" was picked by number; its text comes on the next line.
    AskOther { picked: Vec<String> },
    /// The line doesn't fit the Question; the message says why.
    Invalid(String),
}

/// Reads what the user typed for `question`: option numbers (comma
/// separated for a multi-select), or anything else as the text for "Other".
fn parse_choice(question: &Question, line: &str) -> Choice {
    let line = line.trim();
    if line.is_empty() {
        return Choice::Skip;
    }
    let count = question.options.len();
    let Some(numbers) = numbers(line) else {
        return Choice::Reply {
            picked: Vec::new(),
            other: Some(line.to_owned()),
        };
    };
    if let Some(bad) = numbers.iter().find(|n| **n == 0 || **n > count + 1) {
        return Choice::Invalid(format!("There is no option {bad}."));
    }
    if !question.multi_select && numbers.len() > 1 {
        return Choice::Invalid("Pick one option only.".to_owned());
    }
    let picked: Vec<String> = numbers
        .iter()
        .filter_map(|n| question.options.get(n.checked_sub(1)?))
        .map(|option| option.label.clone())
        .collect();
    if numbers.iter().any(|n| *n == count + 1) {
        Choice::AskOther { picked }
    } else {
        Choice::Reply {
            picked,
            other: None,
        }
    }
}

/// The numbers in `line`, without repeats, when it is nothing but numbers
/// and commas.
fn numbers(line: &str) -> Option<Vec<usize>> {
    let mut numbers = Vec::new();
    for token in line.split([',', ' ']).filter(|token| !token.is_empty()) {
        let number: usize = token.parse().ok()?;
        if !numbers.contains(&number) {
            numbers.push(number);
        }
    }
    (!numbers.is_empty()).then_some(numbers)
}

/// Where a [`Dialog`] is in asking the current Question.
#[derive(Debug)]
enum Stage {
    Choose,
    OtherText { picked: Vec<String> },
    Note { reply: QuestionReply },
    Review,
}

/// What a [`Dialog`] does next.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Show this and read another line.
    Ask(String),
    /// Send this answer.
    Send(QuestionAnswer),
}

/// Asking the user a [`QuestionPrompt`] line by line.
#[derive(Debug)]
pub(crate) struct Dialog {
    prompt: QuestionPrompt,
    index: usize,
    replies: Vec<QuestionReply>,
    stage: Stage,
}

impl Dialog {
    pub(crate) fn new(prompt: QuestionPrompt) -> Self {
        Self {
            prompt,
            index: 0,
            replies: Vec::new(),
            stage: Stage::Choose,
        }
    }

    /// The request being asked about.
    pub(crate) fn request(&self) -> &str {
        &self.prompt.request
    }

    /// The Questions, to ask again later.
    pub(crate) fn into_prompt(self) -> QuestionPrompt {
        self.prompt
    }

    /// What to show first.
    pub(crate) fn opening(&self, agent: &str) -> String {
        let (asker, agent) = who_asks(self.prompt.agent.as_ref(), agent);
        format!("{asker}{agent} asks:\n{}", self.current())
    }

    /// Reads the user's next line.
    pub(crate) fn feed(&mut self, line: &str) -> Step {
        let line = line.trim();
        match std::mem::replace(&mut self.stage, Stage::Choose) {
            Stage::Choose => self.choose(line),
            Stage::OtherText { picked } => {
                let other = (!line.is_empty()).then(|| line.to_owned());
                let reply = QuestionReply {
                    picked,
                    other,
                    notes: None,
                };
                self.after_choice(reply)
            }
            Stage::Note { mut reply } => {
                reply.notes = (!line.is_empty()).then(|| line.to_owned());
                self.push(reply)
            }
            Stage::Review => match line.to_ascii_lowercase().as_str() {
                "y" | "yes" => Step::Send(QuestionAnswer::Answered {
                    replies: std::mem::take(&mut self.replies),
                }),
                "n" | "no" => {
                    self.index = 0;
                    self.replies.clear();
                    self.stage = Stage::Choose;
                    Step::Ask(format!("\nStarting over.\n{}", self.current()))
                }
                DECLINE => Step::Send(QuestionAnswer::Declined),
                _ => {
                    self.stage = Stage::Review;
                    Step::Ask(format!("Please answer y or n. {REVIEW}"))
                }
            },
        }
    }

    fn choose(&mut self, line: &str) -> Step {
        if line.eq_ignore_ascii_case(DECLINE) {
            return Step::Send(QuestionAnswer::Declined);
        }
        let Some(question) = self.question() else {
            return self.finish();
        };
        match parse_choice(question, line) {
            Choice::Skip => self.push(QuestionReply::default()),
            Choice::Invalid(message) => Step::Ask(format!("{message}\n{}", self.hint())),
            Choice::AskOther { picked } => {
                self.stage = Stage::OtherText { picked };
                Step::Ask("Your answer (Enter to skip): ".to_owned())
            }
            Choice::Reply { picked, other } => self.after_choice(QuestionReply {
                picked,
                other,
                notes: None,
            }),
        }
    }

    /// Asks for a note on an answer, or moves on when there is no answer.
    fn after_choice(&mut self, reply: QuestionReply) -> Step {
        if reply.picked.is_empty() && reply.other.is_none() {
            return self.push(reply);
        }
        self.stage = Stage::Note { reply };
        Step::Ask("Add a note (Enter to skip): ".to_owned())
    }

    /// Keeps `reply` and goes on to the next Question, the review or the
    /// end.
    fn push(&mut self, reply: QuestionReply) -> Step {
        self.replies.push(reply);
        self.index += 1;
        if self.index < self.prompt.questions.len() {
            self.stage = Stage::Choose;
            return Step::Ask(format!("\n{}", self.current()));
        }
        if self.prompt.questions.len() > 1 {
            self.stage = Stage::Review;
            return Step::Ask(format!("\n{}\n{REVIEW}", self.review()));
        }
        self.finish()
    }

    /// Sends the replies so far.
    fn finish(&mut self) -> Step {
        Step::Send(QuestionAnswer::Answered {
            replies: std::mem::take(&mut self.replies),
        })
    }

    /// The Question being asked, if any is left.
    fn question(&self) -> Option<&Question> {
        self.prompt.questions.get(self.index)
    }

    /// The current Question and what to type for it.
    fn current(&self) -> String {
        let total = self.prompt.questions.len();
        let Some(question) = self.question() else {
            return String::new();
        };
        format!(
            "{}\n{}",
            question_block(question, self.index, total),
            self.hint()
        )
    }

    /// What to type for the current Question, as a line under it.
    fn hint(&self) -> String {
        let (last, multi_select) = self.question().map_or((1, false), |question| {
            (question.options.len() + 1, question.multi_select)
        });
        let how = if multi_select {
            format!("Pick any of 1-{last}, comma separated")
        } else {
            format!("Pick 1-{last}")
        };
        format!("{how}, or type your own answer; Enter skips, `{DECLINE}` refuses: ")
    }

    /// Every Question with the answer about to be sent.
    fn review(&self) -> String {
        let mut text = "Your answers:".to_owned();
        for (question, reply) in self.prompt.questions.iter().zip(&self.replies) {
            let answer = answer_text(reply).map_or_else(|| "(no answer)".to_owned(), |a| flat(&a));
            let _infallible = write!(text, "\n  [{}] {answer}", flat(&question.header));
            if let Some(notes) = &reply.notes {
                let _infallible = write!(text, " (note: {})", flat(notes));
            }
        }
        text
    }
}

/// The labels picked and the text for "Other", joined with ", ".
fn answer_text(reply: &QuestionReply) -> Option<String> {
    let parts: Vec<&str> = reply
        .picked
        .iter()
        .map(String::as_str)
        .chain(reply.other.as_deref())
        .collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

#[cfg(test)]
mod tests {
    use concierge_client::{
        AnsweredQuestion, FailureKind, PromptAgent, Question, QuestionAnswer, QuestionOption,
        QuestionPrompt, QuestionReply,
    };
    use concierge_core::Harness;

    use super::{Choice, Dialog, Step, answered, parse_choice, prompt as prompt_text, still_waits};

    fn option(label: &str, preview: Option<&str>) -> QuestionOption {
        QuestionOption {
            label: label.to_owned(),
            description: format!("{label} described"),
            preview: preview.map(str::to_owned),
            recommended: label.ends_with("(Recommended)"),
        }
    }

    fn question(header: &str, multi_select: bool) -> Question {
        Question {
            question: format!("Which {header}?"),
            header: header.to_owned(),
            multi_select,
            options: vec![
                option("Summary (Recommended)", Some("# Title\nbody")),
                option("Full", None),
                option("Terse", None),
            ],
        }
    }

    fn asked(questions: Vec<Question>) -> QuestionPrompt {
        QuestionPrompt {
            request: "q1".to_owned(),
            questions,
            agent: None,
        }
    }

    fn reply(picked: &[&str]) -> QuestionReply {
        QuestionReply {
            picked: picked.iter().map(|label| (*label).to_owned()).collect(),
            ..QuestionReply::default()
        }
    }

    #[test]
    fn a_number_picks_the_option_by_its_exact_label() {
        assert_eq!(
            parse_choice(&question("Format", false), "1"),
            Choice::Reply {
                picked: vec!["Summary (Recommended)".to_owned()],
                other: None
            }
        );
    }

    #[test]
    fn a_multi_select_takes_several_numbers_once_each() {
        assert_eq!(
            parse_choice(&question("Format", true), "3, 2 3"),
            Choice::Reply {
                picked: vec!["Terse".to_owned(), "Full".to_owned()],
                other: None
            }
        );
    }

    #[test]
    fn a_single_select_refuses_several_numbers() {
        assert!(matches!(
            parse_choice(&question("Format", false), "1,2"),
            Choice::Invalid(_)
        ));
    }

    #[test]
    fn numbers_out_of_range_are_refused() {
        for line in ["0", "5", "1,9"] {
            assert!(
                matches!(
                    parse_choice(&question("Format", true), line),
                    Choice::Invalid(_)
                ),
                "{line}"
            );
        }
    }

    #[test]
    fn text_that_isnt_numbers_is_the_other_answer() {
        assert_eq!(
            parse_choice(&question("Format", false), "A table, please"),
            Choice::Reply {
                picked: Vec::new(),
                other: Some("A table, please".to_owned())
            }
        );
    }

    #[test]
    fn the_number_after_the_last_option_asks_for_the_other_text() {
        assert_eq!(
            parse_choice(&question("Format", true), "2,4"),
            Choice::AskOther {
                picked: vec!["Full".to_owned()]
            }
        );
    }

    #[test]
    fn an_empty_line_leaves_the_question_unanswered() {
        assert_eq!(parse_choice(&question("Format", false), "  "), Choice::Skip);
        let mut dialog = Dialog::new(asked(vec![question("Format", false)]));
        assert_eq!(
            dialog.feed(""),
            Step::Send(QuestionAnswer::Answered {
                replies: vec![QuestionReply::default()]
            })
        );
    }

    #[test]
    fn one_question_takes_a_choice_then_a_note_and_is_sent() {
        let mut dialog = Dialog::new(asked(vec![question("Format", false)]));
        assert!(matches!(dialog.feed("2"), Step::Ask(ask) if ask.contains("note")));
        assert_eq!(
            dialog.feed("keep it short"),
            Step::Send(QuestionAnswer::Answered {
                replies: vec![QuestionReply {
                    picked: vec!["Full".to_owned()],
                    other: None,
                    notes: Some("keep it short".to_owned()),
                }]
            })
        );
    }

    #[test]
    fn only_a_question_that_no_longer_exists_is_given_up_on() {
        assert!(still_waits(FailureKind::InvalidRequest));
        assert!(!still_waits(FailureKind::UnknownQuestion));
    }

    #[test]
    fn a_bad_number_asks_the_same_question_again() {
        let mut dialog = Dialog::new(asked(vec![question("Format", false)]));
        assert!(matches!(dialog.feed("7"), Step::Ask(ask) if ask.contains("no option 7")));
        assert!(matches!(dialog.feed("1"), Step::Ask(ask) if ask.contains("note")));
    }

    #[test]
    fn other_by_number_reads_its_text_on_the_next_line() {
        let mut dialog = Dialog::new(asked(vec![question("Format", true)]));
        assert!(matches!(dialog.feed("1,4"), Step::Ask(ask) if ask.contains("Your answer")));
        assert!(matches!(dialog.feed("Both"), Step::Ask(ask) if ask.contains("note")));
        assert_eq!(
            dialog.feed(""),
            Step::Send(QuestionAnswer::Answered {
                replies: vec![QuestionReply {
                    picked: vec!["Summary (Recommended)".to_owned()],
                    other: Some("Both".to_owned()),
                    notes: None,
                }]
            })
        );
    }

    #[test]
    fn several_questions_are_reviewed_before_they_are_sent() {
        let mut dialog = Dialog::new(asked(vec![
            question("Format", false),
            question("Tone", true),
        ]));
        assert!(matches!(dialog.feed("1"), Step::Ask(_)));
        let Step::Ask(next) = dialog.feed("") else {
            panic!("expected the second question");
        };
        assert!(next.contains("(2/2) [Tone]"), "{next}");
        assert!(matches!(dialog.feed("2,3"), Step::Ask(_)));
        let Step::Ask(review) = dialog.feed("") else {
            panic!("expected the review");
        };
        assert!(
            review.contains("[Format] Summary (Recommended)"),
            "{review}"
        );
        assert!(review.contains("[Tone] Full, Terse"), "{review}");
        assert!(matches!(dialog.feed("maybe"), Step::Ask(_)));
        assert_eq!(
            dialog.feed("y"),
            Step::Send(QuestionAnswer::Answered {
                replies: vec![reply(&["Summary (Recommended)"]), reply(&["Full", "Terse"])]
            })
        );
    }

    #[test]
    fn n_at_the_review_starts_over_and_only_decline_declines() {
        let mut dialog = Dialog::new(asked(vec![question("A", false), question("B", false)]));
        for line in ["1", "", "1", ""] {
            dialog.feed(line);
        }
        let Step::Ask(again) = dialog.feed("n") else {
            panic!("expected the first question again");
        };
        assert!(again.contains("(1/2) [A]"), "{again}");
        for line in ["2", "", "3", ""] {
            dialog.feed(line);
        }
        assert_eq!(
            dialog.feed("y"),
            Step::Send(QuestionAnswer::Answered {
                replies: vec![reply(&["Full"]), reply(&["Terse"])]
            })
        );
        let mut dialog = Dialog::new(asked(vec![question("A", false), question("B", false)]));
        for line in ["1", "", "1", ""] {
            dialog.feed(line);
        }
        assert_eq!(dialog.feed("decline"), Step::Send(QuestionAnswer::Declined));
    }

    #[test]
    fn declining_at_a_question_sends_a_decline() {
        let mut dialog = Dialog::new(asked(vec![question("Format", false)]));
        assert_eq!(dialog.feed("Decline"), Step::Send(QuestionAnswer::Declined));
    }

    #[test]
    fn a_subagents_questions_name_its_harness_and_its_work() {
        let theirs = QuestionPrompt {
            agent: Some(PromptAgent {
                call: "a1".to_owned(),
                description: Some("Draft the letter".to_owned()),
                harness: Harness::Muse,
            }),
            ..asked(vec![question("Format", false)])
        };
        let named = "Subagent on Muse Code: Draft the letter\nMuse asks:\n";

        assert!(prompt_text(&theirs, "Claude").starts_with(named));
        assert!(Dialog::new(theirs).opening("Claude").starts_with(named));
    }

    #[test]
    fn a_prompt_shows_chips_numbered_options_previews_and_other() {
        let text = prompt_text(&asked(vec![question("Format", false)]), "Claude");
        assert_eq!(
            text,
            "Claude asks:\n[Format] Which Format?\n  1) Summary (recommended)\n       Summary (Recommended) described\n       │ # Title\n       │ body\n  2) Full\n       Full described\n  3) Terse\n       Terse described\n  4) Other (type your answer)"
        );
    }

    #[test]
    fn every_text_field_of_a_prompt_is_shown_not_obeyed() {
        let hostile = "x\u{1b}[2Jy\u{202E}z\u{9b}w";
        let ask = Question {
            question: format!("Q {hostile}"),
            header: format!("H {hostile}"),
            multi_select: false,
            options: vec![QuestionOption {
                label: format!("L {hostile}"),
                description: format!("D {hostile}"),
                preview: Some(format!("P {hostile}")),
                recommended: false,
            }],
        };
        let prompt = asked(vec![ask]);
        let dialog = Dialog::new(prompt.clone());
        for text in [prompt_text(&prompt, "Claude"), dialog.opening("Claude")] {
            assert!(!text.contains(['\u{1b}', '\u{202E}', '\u{9b}']), "{text:?}");
            assert_eq!(text.matches("\\u{1b}").count(), 5, "{text:?}");
            assert_eq!(text.matches("\\u{202e}").count(), 5, "{text:?}");
        }
    }

    #[test]
    fn the_history_block_shows_answers_notes_and_a_decline() {
        let questions = vec![
            AnsweredQuestion {
                header: "Format".to_owned(),
                question: "Which format?".to_owned(),
                answer: Some("Full, Terse".to_owned()),
                notes: Some("short".to_owned()),
            },
            AnsweredQuestion {
                header: "Tone".to_owned(),
                question: "Which tone?".to_owned(),
                answer: None,
                notes: None,
            },
        ];
        assert_eq!(
            answered(&questions, false, "Claude"),
            "Claude asked:\n  [Format] Which format?\n    → Full, Terse\n    note: short\n  [Tone] Which tone?\n    → (no answer)"
        );
        assert!(answered(&questions, true, "Claude").contains("→ (declined)"));
        assert!(answered(&questions, false, "Pi").starts_with("Pi asked:\n"));
    }
}
