//! `userInput/request` to questions.

use ensemblr_harness::{Event, PermissionDecision, PermissionRequestId, QuestionRequest};
use serde_json::{Map, Value, json};

use super::{Translator, string, tools};

/// The questions of one card waiting for the user.
#[derive(Debug)]
pub(super) struct Pending(Vec<Asked>);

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
        self.questions.insert(id, Pending(pending));
        out.push(Event::Question(request));
    }

    /// Withdraws the card of a question Muse settled without us.
    pub(super) fn settled(&mut self, params: &Value, out: &mut Vec<Event>) {
        let id = string(params, "userInputId");
        if self.questions.remove(id).is_some() {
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
        .0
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

/// One answer of a question: its picked labels, and what isn't one as free text.
fn answer(asked: &Asked, text: &str, note: Option<&str>) -> Value {
    let Asked {
        id,
        labels,
        multiple,
        ..
    } = asked;
    let multiple = *multiple;
    let mut answer = Map::new();
    answer.insert("questionId".to_owned(), id.clone().into());
    if labels.iter().any(|label| label == text) {
        let key = if multiple {
            "selectedLabels"
        } else {
            "selectedLabel"
        };
        let value = if multiple { json!([text]) } else { json!(text) };
        answer.insert(key.to_owned(), value);
    } else if multiple {
        let (picked, other): (Vec<&str>, Vec<&str>) = text
            .split(", ")
            .partition(|part| labels.iter().any(|label| label == part));
        if !picked.is_empty() {
            answer.insert("selectedLabels".to_owned(), json!(picked));
        }
        if !other.is_empty() {
            answer.insert("freeText".to_owned(), other.join(", ").into());
        }
    } else {
        answer.insert("freeText".to_owned(), text.into());
    }
    if let Some(note) = note {
        answer.insert("note".to_owned(), note.into());
    }
    Value::Object(answer)
}
