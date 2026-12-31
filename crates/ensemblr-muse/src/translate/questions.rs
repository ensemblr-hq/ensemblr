//! `userInput/request` to questions.

use ensemblr_harness::{Event, PermissionDecision, PermissionRequestId, QuestionRequest};
use serde_json::{Map, Value, json};

use super::{Translator, string, tools};

/// The questions of one card waiting for the user.
#[derive(Debug)]
pub(super) struct Pending {
    /// The card's questions, in order.
    asked: Vec<Asked>,
    /// The `outcome` Muse settles with once it takes the answer last built.
    expected: Option<&'static str>,
}

impl Pending {
    /// Records that the request `method` is about to answer this card.
    pub(super) fn sent(&mut self, method: &str) {
        self.expected = Some(if method == "userInput/cancel" {
            "cancelled"
        } else {
            "answered"
        });
    }
}

/// What answering one question needs.
#[derive(Debug)]
struct Asked {
    /// Its text, which the daemon keys the answer by.
    question: String,
    /// Muse's id for it.
    id: String,
    /// Its option labels.
    labels: Vec<String>,
    /// Whether several may be picked.
    multiple: bool,
}

impl Translator {
    /// The Question card of a `userInput/requested`.
    pub(super) fn question(&mut self, params: &Value, out: &mut Vec<Event>) {
        let id = string(params, "userInputId").to_owned();
        if id.is_empty() || self.questions.contains_key(&id) {
            return;
        }
        let input = tools::ask_user_question(params);
        let request = QuestionRequest::read(
            PermissionRequestId::new(id.clone()),
            &input,
            Some(string(params, "itemId").to_owned()),
        );
        let Some(request) = request else {
            out.push(Event::Unknown(params.clone()));
            return;
        };
        let pending = params
            .get("questions")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|question| Asked {
                question: string(question, "question").to_owned(),
                id: string(question, "id").to_owned(),
                labels: labels(question),
                multiple: question.pointer("/selection/mode").and_then(Value::as_str)
                    == Some("multiple"),
            })
            .collect();
        self.questions.insert(
            id,
            Pending {
                asked: pending,
                expected: None,
            },
        );
        out.push(Event::Question(request));
    }

    /// Withdraws the card of a question Muse settled without us. Muse may
    /// say it settled before our own request's reply is handled.
    pub(super) fn settled(&mut self, params: &Value, out: &mut Vec<Event>) {
        let id = string(params, "userInputId");
        let outcome = params.get("outcome").and_then(Value::as_str);
        if let Some(pending) = self.questions.remove(id)
            && (pending.expected.is_none() || pending.expected != outcome)
        {
            out.push(Event::PermissionCancelled(PermissionRequestId::new(
                id.to_owned(),
            )));
        }
    }

    /// Withdraws every question still waiting.
    pub(super) fn cancel_questions(&mut self, out: &mut Vec<Event>) {
        let mut ids: Vec<String> = self.questions.drain().map(|(id, _)| id).collect();
        ids.sort();
        out.extend(
            ids.into_iter()
                .map(|id| Event::PermissionCancelled(PermissionRequestId::new(id))),
        );
    }
}

/// The option labels of one question.
fn labels(question: &Value) -> Vec<String> {
    question
        .get("options")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|option| string(option, "label").to_owned())
        .collect()
}

/// The method and answers that settle `pending` as `decision` says.
pub(super) fn reply(pending: &Pending, decision: &PermissionDecision) -> (&'static str, Value) {
    let input = match decision {
        PermissionDecision::Allow {
            updated_input: Some(input),
        } => Some(input),
        PermissionDecision::Allow {
            updated_input: None,
        }
        | PermissionDecision::Deny { .. } => None,
    };
    let given = input.and_then(|input| input.get("answers")?.as_object());
    let Some(given) = given.filter(|given| !given.is_empty()) else {
        return ("userInput/cancel", json!({}));
    };
    let answers: Vec<Value> = pending
        .asked
        .iter()
        .filter_map(|asked| {
            let text = given.get(&asked.question)?.as_str()?;
            let note = input.and_then(|input| {
                input
                    .get("annotations")?
                    .get(&asked.question)?
                    .get("notes")?
                    .as_str()
            });
            Some(answer(asked, text, note))
        })
        .collect();
    ("userInput/answer", json!({"answers": answers}))
}

/// One answer of a question: its picked labels, else what was written as free
/// text.
///
/// Muse takes exactly one of `selectedLabel`, `selectedLabels` and `freeText`,
/// so text written beside picked labels goes in `note`, before any note.
fn answer(asked: &Asked, text: &str, note: Option<&str>) -> Value {
    let Asked {
        id,
        labels,
        multiple,
        ..
    } = asked;
    let mut answer = Map::new();
    answer.insert("questionId".to_owned(), id.clone().into());
    let exact = labels.iter().any(|label| label == text);
    let (picked, other) = match (*multiple, exact) {
        (_, true) => (vec![text], ""),
        (true, false) => split_labels(text, labels),
        (false, false) => (Vec::new(), text),
    };
    let mut notes = Vec::new();
    if picked.is_empty() {
        answer.insert("freeText".to_owned(), other.into());
    } else {
        if *multiple {
            answer.insert("selectedLabels".to_owned(), json!(picked));
        } else {
            answer.insert("selectedLabel".to_owned(), json!(text));
        }
        notes.extend((!other.is_empty()).then_some(other));
    }
    notes.extend(note);
    if !notes.is_empty() {
        answer.insert("note".to_owned(), notes.join("\n").into());
    }
    Value::Object(answer)
}

/// Splits `text`, labels and then own text joined with ", ", into the known
/// `labels` at its front and the rest. A label may itself contain ", ", so the
/// longest label that fits wins.
fn split_labels<'a>(text: &'a str, labels: &[String]) -> (Vec<&'a str>, &'a str) {
    let mut picked = Vec::new();
    let mut rest = text;
    while let Some(length) = labels
        .iter()
        .filter(|label| {
            rest.strip_prefix(label.as_str())
                .is_some_and(|after| after.is_empty() || after.starts_with(", "))
        })
        .map(String::len)
        .filter(|length| *length > 0)
        .max()
    {
        let (label, after) = rest.split_at(length);
        picked.push(label);
        rest = after.strip_prefix(", ").unwrap_or(after);
    }
    (picked, rest)
}
