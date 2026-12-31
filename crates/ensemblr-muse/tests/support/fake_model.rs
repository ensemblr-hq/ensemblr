//! A scripted model on a loopback port, speaking the part of the Responses API
//! that `muse` uses, so the real CLI runs its tools without a login.
//!
//! It needs only `std` and `serde_json`, so another crate's tests can include
//! it with `#[path]`.

use std::fmt::Write as _;
use std::io::{self, BufRead, BufReader, Read, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

/// A prompt holding this word plays [`FakeModel::script`].
pub(crate) const PROMPT: &str = "SCRIPTED";

/// A subagent whose objective holds this word plays
/// [`FakeModel::child_script`].
pub(crate) const CHILD_OBJECTIVE: &str = "CHILD-OBJECTIVE";

/// One answer of the model. A script's steps are played in order, one per tool
/// result the turn has so far; past its end the model answers [`DONE`].
#[derive(Debug, Clone)]
pub(crate) enum Step {
    /// Call the tool of this name with this input.
    Call(String, Value),
    /// Take this long, then answer [`DONE`].
    Sleep(Duration),
}

/// The text the model ends a turn with.
pub(crate) const DONE: &str = "done";

/// How `muse` asks for the summary of a compaction. It asks again until every
/// heading it names is there.
const SUMMARIZE: &str = "Summarize the preceding session";

/// Builds a [`Step::Call`].
///
/// `name` is the tool's name as `muse` offers it and `input` its arguments.
/// Returns the step.
pub(crate) fn call(name: &str, input: Value) -> Step {
    Step::Call(name.to_owned(), input)
}

/// What the server's threads share.
#[derive(Debug, Default)]
struct State {
    script: Vec<Step>,
    child: Vec<Step>,
    requests: Vec<Value>,
}

/// The model's HTTP server. Its threads end with the test's process.
#[derive(Debug)]
pub(crate) struct FakeModel {
    port: u16,
    state: Arc<Mutex<State>>,
}

impl FakeModel {
    /// Listens on a free loopback port.
    ///
    /// Returns the running server.
    ///
    /// # Errors
    ///
    /// When the port can't be bound.
    pub(crate) fn start() -> io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let port = listener.local_addr()?.port();
        let state: Arc<Mutex<State>> = Arc::default();
        let shared = Arc::clone(&state);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let shared = Arc::clone(&shared);
                thread::spawn(move || {
                    if let Err(error) = serve(&stream, &shared) {
                        eprintln!("fake model: {error}");
                    }
                });
            }
        });
        Ok(Self { port, state })
    }

    /// The `base_url` for `muse`'s `endpoint_transport`.
    pub(crate) fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}/v1", self.port)
    }

    /// Sets the `steps` played by every turn whose prompt holds [`PROMPT`].
    pub(crate) fn script(&self, steps: impl IntoIterator<Item = Step>) {
        lock(&self.state).script = steps.into_iter().collect();
    }

    /// Sets the `steps` played by a subagent spawned with [`CHILD_OBJECTIVE`].
    pub(crate) fn child_script(&self, steps: impl IntoIterator<Item = Step>) {
        lock(&self.state).child = steps.into_iter().collect();
    }

    /// How many requests the model has had: one per step of a turn.
    pub(crate) fn requests(&self) -> usize {
        lock(&self.state).requests.len()
    }

    /// The first tool result holding `needle` that has reached the model, which
    /// is how a test knows `muse` is done with that call. `""` takes any.
    pub(crate) fn output(&self, needle: &str) -> Option<String> {
        outputs(&lock(&self.state).requests)
            .into_iter()
            .find(|output| output.contains(needle))
    }
}

/// Locks `mutex`, poisoned or not, and returns the guard.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The text of every tool result in `requests`.
fn outputs(requests: &[Value]) -> Vec<String> {
    requests
        .iter()
        .filter_map(|request| request["input"].as_array())
        .flatten()
        .filter(|item| item["type"] == "function_call_output")
        .map(|item| {
            item["output"]
                .as_str()
                .map_or_else(|| item["output"].to_string(), str::to_owned)
        })
        .collect()
}

/// Reads one request from `stream` and answers it from `state`.
///
/// # Errors
///
/// When the connection breaks or the body isn't JSON.
fn serve(stream: &TcpStream, state: &Mutex<State>) -> io::Result<()> {
    let mut reader = BufReader::new(stream);
    let mut writer = stream;
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") {
        if reader.read_line(&mut head)? == 0 {
            return Ok(());
        }
    }
    let head = head.to_ascii_lowercase();
    if !head.starts_with("post ") {
        return writer.write_all(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\n\r\n");
    }
    if head.contains("expect: 100-continue") {
        writer.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
    }
    let length = head
        .lines()
        .find_map(|line| line.strip_prefix("content-length:"))
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let request: Value = serde_json::from_slice(&body)?;

    let (step, number) = {
        let mut shared = lock(state);
        shared.requests.push(request.clone());
        (next_step(&request, &shared), shared.requests.len())
    };
    let output = match step {
        Some(Step::Call(name, input)) => json!({
            "type": "function_call",
            "id": format!("fc_{number}"),
            "call_id": format!("call_{number}"),
            "name": name,
            "arguments": input.to_string(),
            "status": "completed",
        }),
        step => {
            if let Some(Step::Sleep(pause)) = step {
                thread::sleep(pause);
            }
            json!({
                "type": "message",
                "id": format!("msg_{number}"),
                "role": "assistant",
                "status": "completed",
                "content": [{"type": "output_text", "text": answer(&request), "annotations": []}],
            })
        }
    };
    let answer = if request["stream"] == true {
        events(&request["model"], number, &output)
    } else {
        let body = response(&request["model"], number, "completed", &json!([output])).to_string();
        format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
            body.len()
        )
    };
    writer.write_all(answer.as_bytes())
}

/// The text that answers `request`: [`DONE`], or, when `muse` asks for a
/// compaction's summary, the headings it wants with [`DONE`] under each.
fn answer(request: &Value) -> String {
    let last = request["input"].as_array().and_then(|items| items.last());
    let prompt = last.and_then(|item| item["content"].as_str());
    let headings: Vec<_> = prompt
        .filter(|prompt| prompt.starts_with(SUMMARIZE))
        .into_iter()
        .flat_map(str::lines)
        .filter(|line| line.starts_with("## "))
        .map(|heading| format!("{heading}\n{DONE}"))
        .collect();
    if headings.is_empty() {
        DONE.to_owned()
    } else {
        headings.join("\n")
    }
}

/// The step of `state`'s scripts that answers `request`, or `None` for a plain
/// answer: a request with no tools, or a turn with no script.
fn next_step(request: &Value, state: &State) -> Option<Step> {
    let tools = request["tools"].as_array()?;
    let offers_tools = tools.iter().any(|tool| {
        tool["tools"]
            .as_array()
            .map_or_else(|| std::slice::from_ref(tool), Vec::as_slice)
            .iter()
            .any(|tool| tool["name"] == "bash" || tool["name"] == "read_file")
    });
    if !offers_tools {
        return None;
    }
    let items = request["input"].as_array()?;
    let says = |item: &Value, word: &str| item["role"] == "user" && item.to_string().contains(word);
    let prompt = items.iter().rposition(|item| says(item, PROMPT));
    let script = if prompt.is_some() {
        &state.script
    } else if items.iter().any(|item| says(item, CHILD_OBJECTIVE)) {
        &state.child
    } else {
        return None;
    };
    let done = items[prompt.unwrap_or(0)..]
        .iter()
        .filter(|item| item["type"] == "function_call_output")
        .count();
    script.get(done).cloned()
}

/// Response `number` of `model`, with this `status` and `output`.
fn response(model: &Value, number: usize, status: &str, output: &Value) -> Value {
    json!({
        "id": format!("resp_{number}"),
        "object": "response",
        "model": model,
        "status": status,
        "output": output,
        "usage": {"input_tokens": 10, "output_tokens": 5, "total_tokens": 15},
    })
}

/// The whole HTTP answer streaming `output` as response `number` of `model`.
fn events(model: &Value, number: usize, output: &Value) -> String {
    let response = |status: &str, output: Value| response(model, number, status, &output);
    let mut events = vec![(
        "response.created",
        json!({"response": response("in_progress", json!([]))}),
    )];
    if output["type"] == "message" {
        events.push((
            "response.output_item.added",
            json!({"output_index": 0, "item": {
                "type": "message", "id": output["id"], "role": "assistant",
                "status": "in_progress", "content": [],
            }}),
        ));
        events.push((
            "response.output_text.delta",
            json!({"output_index": 0, "content_index": 0, "item_id": output["id"],
                   "delta": output["content"][0]["text"]}),
        ));
    }
    events.push((
        "response.output_item.done",
        json!({"output_index": 0, "item": output}),
    ));
    events.push((
        "response.completed",
        json!({"response": response("completed", json!([output]))}),
    ));

    let mut answer =
        "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n"
            .to_owned();
    for (sequence, (kind, mut data)) in events.into_iter().enumerate() {
        data["type"] = json!(kind);
        data["sequence_number"] = json!(sequence);
        let _ = write!(answer, "event: {kind}\ndata: {data}\n\n");
    }
    answer
}
