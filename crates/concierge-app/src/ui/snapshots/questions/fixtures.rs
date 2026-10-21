//! What the Questions scenes show: the Questions Claude asks and the Task's
//! history around them.

use concierge_client::{
    AnsweredQuestion, Author, Entry, EntryKind, Question, QuestionOption, QuestionPrompt,
};

use crate::ui::snapshots::entry;

/// How far the Task's history has got.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Transcript {
    /// Claude waits for the answers.
    Asking,
    /// The user answered, and Claude went on.
    Answered,
    /// The user declined, and Claude went on.
    Declined,
}

pub(super) fn option(label: &str, description: &str, preview: Option<&str>) -> QuestionOption {
    QuestionOption {
        label: label.to_owned(),
        description: description.to_owned(),
        preview: preview.map(str::to_owned),
        recommended: label.ends_with("(Recommended)"),
    }
}

const ONE_TABLE: &str = "```markdown\n# March 2026\n\n| Vendor    | Amount    |\n| --------- | --------: |\n| ACME GmbH | €1,240.00 |\n| Linear    |    €96.00 |\n| Figma     |    €45.00 |\n| Hetzner   |    €38.12 |\n\n**Total: €1,419.12**\n```";

const BY_CATEGORY: &str = "```markdown\n## Software\n- Linear: €96.00\n- Figma: €45.00\n\n## Hosting\n- Hetzner: €38.12\n\n## Services\n- ACME GmbH: €1,240.00\n```";

const PLAIN_LIST: &str = "ACME GmbH      €1,240.00\nLinear            €96.00\nFigma             €45.00\nHetzner           €38.12";

/// What Claude asks before writing up the March invoices.
pub(super) fn prompt() -> QuestionPrompt {
    QuestionPrompt {
        request: "ask-1".to_owned(),
        questions: vec![
            Question {
                question: "How should the summary for your accountant be laid out?".to_owned(),
                header: "Layout".to_owned(),
                multi_select: false,
                options: vec![
                    option(
                        "One table (Recommended)",
                        "Every invoice in one table, the total underneath",
                        Some(ONE_TABLE),
                    ),
                    option(
                        "By category",
                        "Software, hosting and services under their own headings",
                        Some(BY_CATEGORY),
                    ),
                    option(
                        "Plain list",
                        "One line per invoice, nothing else",
                        Some(PLAIN_LIST),
                    ),
                ],
            },
            Question {
                question: "What should go in it besides the invoices?".to_owned(),
                header: "Extras".to_owned(),
                multi_select: true,
                options: vec![
                    option(
                        "VAT breakdown",
                        "The tax on each invoice in its own column",
                        None,
                    ),
                    option("Due dates", "When each invoice has to be paid", None),
                    option("PDF links", "A link to each invoice's file", None),
                ],
            },
            Question {
                question: "Where should I save it?".to_owned(),
                header: "Location".to_owned(),
                multi_select: false,
                options: vec![
                    option(
                        "Next to the PDFs (Recommended)",
                        "Invoices/2026-03/march-summary.md",
                        None,
                    ),
                    option("Scratch only", "Keep it out of your Folders", None),
                ],
            },
        ],
    }
}

/// One long Question with long descriptions, to see them wrap.
pub(super) fn long_prompt() -> QuestionPrompt {
    QuestionPrompt {
        request: "ask-long".to_owned(),
        questions: vec![Question {
            question: "Your accountant asked for the March invoices by Friday, but two of them \
                       are in dollars and the bank converted them at different rates on different \
                       days. Which rate should the summary use for the dollar invoices?"
                .to_owned(),
            header: "Rate".to_owned(),
            multi_select: false,
            options: vec![
                option(
                    "The bank's rate (Recommended)",
                    "Use what the bank actually charged on the day each payment left your \
                     account, so the summary matches your statements to the cent, even though \
                     the two invoices end up converted at slightly different rates.",
                    None,
                ),
                option(
                    "The ECB reference rate",
                    "Use the European Central Bank's reference rate for each invoice date, which \
                     is what most accountants expect, and note the difference to the bank's \
                     figures underneath the table.",
                    None,
                ),
            ],
        }],
    }
}

/// One Question with four options and previews, the first recommended.
pub(super) fn four_prompt() -> QuestionPrompt {
    QuestionPrompt {
        request: "ask-four".to_owned(),
        questions: vec![Question {
            question: "Which format should the summary file be?".to_owned(),
            header: "Format".to_owned(),
            multi_select: false,
            options: vec![
                option(
                    "Markdown (Recommended)",
                    "Reads well anywhere, and your accountant's tools import it",
                    Some(ONE_TABLE),
                ),
                option(
                    "CSV",
                    "One row per invoice, for a spreadsheet",
                    Some(
                        "```csv\nvendor,amount\nACME GmbH,1240.00\nLinear,96.00\nFigma,45.00\nHetzner,38.12\n```",
                    ),
                ),
                option(
                    "PDF",
                    "A printable page with the totals",
                    Some(
                        "**March 2026**\n\nFour invoices, *€1,419.12* in all. One page, A4, with the PDFs attached.",
                    ),
                ),
                option("Plain text", "No formatting at all", Some(PLAIN_LIST)),
            ],
        }],
    }
}

/// The Quick panel's one Question, whose options preview a drawing.
pub(super) fn quick_prompt() -> QuestionPrompt {
    QuestionPrompt {
        request: "ask-2".to_owned(),
        questions: vec![Question {
            question: "Which layout should the header use?".to_owned(),
            header: "Header".to_owned(),
            multi_select: false,
            options: vec![
                option(
                    "Logo left (Recommended)",
                    "The logo beside the issue's title",
                    Some(
                        "┌──────────────────────────────┐\n│ [logo]  The Weekly · No. 12  │\n├──────────────────────────────┤\n│ Lead story                   │\n└──────────────────────────────┘",
                    ),
                ),
                option(
                    "Centred",
                    "The logo above a centred title",
                    Some(
                        "┌──────────────────────────────┐\n│            [logo]            │\n│     The Weekly · No. 12      │\n├──────────────────────────────┤\n│ Lead story                   │\n└──────────────────────────────┘",
                    ),
                ),
            ],
        }],
    }
}

fn message(sequence: u64, author: Author, text: &str) -> Entry {
    entry(
        sequence,
        EntryKind::Message {
            author,
            text: text.to_owned(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            sender: None,
        },
    )
}

fn answered(
    header: &str,
    question: &str,
    answer: Option<&str>,
    notes: Option<&str>,
) -> AnsweredQuestion {
    AnsweredQuestion {
        header: header.to_owned(),
        question: question.to_owned(),
        answer: answer.map(str::to_owned),
        notes: notes.map(str::to_owned),
    }
}

/// The open Task's history up to Claude asking, and after it as far as
/// `transcript` says.
pub(super) fn history(transcript: Transcript) -> Vec<Entry> {
    let mut history = vec![
        message(
            1,
            Author::User,
            "Write up March's invoices for my accountant.",
        ),
        message(
            2,
            Author::Claude,
            "I found four invoices for March. A few questions before I write it up.",
        ),
        entry(
            3,
            EntryKind::ToolCall {
                call: "toolu_ask".to_owned(),
                tool: "AskUserQuestion".to_owned(),
                input: "{}".to_owned(),
            },
        ),
    ];
    if transcript == Transcript::Asking {
        return history;
    }
    let declined = transcript == Transcript::Declined;
    let (layout, extras) = if declined {
        (None, None)
    } else {
        (
            Some("One table (Recommended)"),
            Some("VAT breakdown, PDF links, Payment status"),
        )
    };
    let questions = vec![
        answered(
            "Layout",
            "How should the summary for your accountant be laid out?",
            layout,
            (!declined).then_some("She likes the total at the top"),
        ),
        answered(
            "Extras",
            "What should go in it besides the invoices?",
            extras,
            None,
        ),
        answered("Location", "Where should I save it?", None, None),
    ];
    let after = if declined {
        "No problem. I'll use one table with the total underneath and save it next to the PDFs."
    } else {
        "Got it: one table with the total on top, VAT and links to the PDFs, and a column for \
         whether each invoice is paid."
    };
    history.extend([
        entry(
            4,
            EntryKind::Questions {
                call: Some("toolu_ask".to_owned()),
                questions,
                declined,
            },
        ),
        entry(
            5,
            EntryKind::ToolResult {
                call: "toolu_ask".to_owned(),
                output: "User has answered your questions".to_owned(),
                failed: false,
                refused: false,
            },
        ),
        message(6, Author::Claude, after),
    ]);
    history
}
