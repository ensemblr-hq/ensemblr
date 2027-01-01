//! Scripts: JSON Lines files, one step per line, tagged by `step`.
//!
//! A file holds one or more turns, each ended by `{"step":"end"}` (the end
//! of the file ends the last one). Each message the session gets plays the
//! next turn; after the last it starts again from the first, so a session
//! never runs dry. Blank lines and lines starting with `//` are skipped. An
//! optional first line `{"step":"script","name":…,"version":1}` names the
//! file and can set `tokens_per_delta`, `start_failure`, or `resume_failure`.
//! A `control_failure` can refuse or time out a settings change.
//! Start and resume failures use an object with a `cause` and optional `stderr`.
//!
//! | `step` | Fields |
//! |---|---|
//! | `script` | `name`, `version: 1`, `tokens_per_delta?: [min, max]` (default `[1, 1]`) |
//! | `thinking`, `text` | `tokens: n` (made-up words) or `literal: "…"`, exactly one |
//! | `tool` | `name`, `input`, `result: "…"` or `{"lines": n}`, `took_ms?`, `is_error?`, `permission?: {wait_ms, on_timeout: "allow" or "deny"}` |
//! | `tasks` | `todos: [{content, status: "pending", "in_progress" or "completed", active_form}]` |
//! | `subagent` | `description`, `prompt?`, `steps` (`text`, `thinking` and `tool` only), `summary`, `outcome?` (`completed`, `stopped` or `failed`) |
//! | `background_start` | `id`, `kind`, `description` |
//! | `background_progress` | `id`, `usage?`, `last_tool?`, `summary?` |
//! | `background_end` | `id`, `outcome`, `summary` |
//! | `goal` | `goal: {objective, status, …}` or `goal: null` |
//! | `pause` | `ms` |
//! | `rate_limit` | `resets_in_s?`; ends the turn |
//! | `failure` | `kind`, `text?`, `http_status?`; ends the turn |
//! | `retry` | `attempt?`, `max_attempts?`, `delay_ms?`, `text?`, `http_status?` |
//! | `compaction` | `phase` (started, completed, failed or cancelled), `text?` |
//! | `warning` | `source`, `name?`, `text` |
//! | `connector` | `name`, `status`, `error` |
//! | `rate_window` | `status`, `window`, `resets_in_s` |
//! | `crash` | `code`, `stderr`; the session exits |
//! | `end` | ends the turn |

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_harness::{
    Background, BackgroundEnded, BackgroundOutcome, BackgroundStarted, Event, FailureKind, Goal,
    HarnessFailure, HarnessWarning, HarnessWarningSource, McpServer, Retry, TaskUsage,
};
use serde::Deserialize;
use serde_json::{Map, Value};

pub(crate) mod errors;
use errors::{Compaction, ControlFailure, Kind, ResumeFailure, Source, StartupFailure};

/// A script: its turns, in order.
#[derive(Debug, Clone, PartialEq)]
pub struct Script {
    /// Its name: the file's stem, which a model names it by.
    pub name: String,
    /// How many tokens each streamed delta carries, at least and at most.
    pub tokens_per_delta: (u32, u32),
    /// What a new Session fails with, if scripted.
    pub(crate) start_failure: Option<StartupFailure>,
    /// What a resumed Session fails with, if scripted.
    pub(crate) resume_failure: Option<ResumeFailure>,
    /// The refusal a settings change returns, if scripted.
    pub(crate) control_failure: Option<ControlFailure>,
    /// The Factory commands its Sessions report as ones they can't run.
    pub(crate) unavailable_commands: Vec<String>,
    /// Its turns, each at least one step long.
    pub turns: Vec<Vec<Step>>,
}

/// One step of a turn.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// A thinking block.
    Thinking(Words),
    /// A text block.
    Text(Words),
    /// A tool call and its result.
    Tool(Tool),
    /// A `TodoWrite` call with these tasks.
    Tasks(Vec<Todo>),
    /// An `Agent` call that runs a Subagent in the background.
    Subagent(Subagent),
    /// A command a skill runs while it loads, asked about first as Claude
    /// Code's `PreSkillShellCommand` hook asks. The turn's text then says
    /// whether it ran.
    SkillCommand {
        /// The skill's name.
        skill: String,
        /// The command.
        command: String,
    },
    /// A background task's lifecycle or progress.
    Background(Background),
    /// A confirmed goal or its absence.
    Goal(Option<Goal>),
    /// Nothing, for this long (scaled by the rate).
    Pause(Duration),
    /// The provider's rate limit ends the turn.
    RateLimit {
        /// When it resets, from now.
        resets_in: Option<Duration>,
    },
    /// A driver event, ending the turn if it is a failure.
    Driver(Box<Event>),
    /// A usage window's status and reset, relative to when it is reported.
    RateWindow {
        /// The provider's usage status.
        status: String,
        /// Which usage window it describes.
        window: String,
        /// Seconds until the window resets.
        resets_in_s: u64,
    },
    /// A report of a Connector that could not connect.
    Connector(McpServer),
    /// The Harness exits.
    Crash {
        /// Its exit code.
        code: i32,
        /// What it wrote to stderr.
        stderr: String,
    },
}

/// What a text or thinking block says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Words {
    /// This many made-up words.
    Tokens(u32),
    /// Exactly this.
    Literal(String),
}

/// A tool call.
#[derive(Debug, Clone, PartialEq)]
pub struct Tool {
    /// The tool, as Claude Code names it: `Read`, `Bash`.
    pub name: String,
    /// Its input.
    pub input: Value,
    /// What it returns.
    pub result: ToolOutput,
    /// How long it runs; made up when `None`.
    pub took: Option<Duration>,
    /// Whether it fails.
    pub is_error: bool,
    /// Whether it asks for permission first, and what happens when nobody
    /// answers.
    pub permission: Option<PermissionWait>,
}

/// What a tool call returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolOutput {
    /// This text.
    Text(String),
    /// This many made-up lines.
    Lines(u32),
}

/// A permission request nobody may answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionWait {
    /// How long the session waits for an answer.
    pub wait: Duration,
    /// What it does when none comes: it withdraws the request, then runs
    /// the call or refuses it.
    pub on_timeout: OnTimeout,
}

/// What an unanswered permission request turns into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnTimeout {
    /// The call runs.
    Allow,
    /// The call is refused.
    Deny,
}

/// One task of a `tasks` step.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Todo {
    /// What it is.
    pub content: String,
    /// Where it stands.
    pub status: TodoStatus,
    /// What shows while it is under way.
    pub active_form: String,
}

/// Where a task stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TodoStatus {
    /// Not started.
    Pending,
    /// Under way.
    InProgress,
    /// Done.
    Completed,
}

/// A Subagent.
#[derive(Debug, Clone, PartialEq)]
pub struct Subagent {
    /// What it is asked to do.
    pub description: String,
    /// Its prompt; the description when `None`.
    pub prompt: Option<String>,
    /// What it does: text, thinking and tool steps only.
    pub steps: Vec<Step>,
    /// What it reports when it ends.
    pub summary: String,
    /// How it ends.
    pub outcome: SubagentOutcome,
}

/// How a Subagent ends.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubagentOutcome {
    /// It finishes.
    #[default]
    Completed,
    /// It is stopped.
    Stopped,
    /// It fails.
    Failed,
}

/// A script that doesn't read: where, and why.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{}:{line}: {reason}", file.display())]
pub struct ScriptError {
    /// The file, or the directory for a problem with the directory.
    pub file: PathBuf,
    /// The line, from 1; 0 for the file as a whole.
    pub line: usize,
    /// What is wrong.
    pub reason: String,
}

/// A line as it reads, before the rules between fields are checked.
#[derive(Debug, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case", deny_unknown_fields)]
enum Line {
    Script {
        name: String,
        version: u32,
        tokens_per_delta: Option<[u32; 2]>,
        start_failure: Option<StartupFailure>,
        resume_failure: Option<ResumeFailure>,
        control_failure: Option<ControlFailure>,
        #[serde(default)]
        unavailable_commands: Vec<String>,
    },
    Thinking {
        tokens: Option<u32>,
        literal: Option<String>,
    },
    Text {
        tokens: Option<u32>,
        literal: Option<String>,
    },
    Tool {
        name: String,
        input: Value,
        result: Output,
        took_ms: Option<u64>,
        #[serde(default)]
        is_error: bool,
        permission: Option<Permission>,
    },
    Tasks {
        todos: Vec<Todo>,
    },
    SkillCommand {
        skill: String,
        command: String,
    },
    Subagent {
        description: String,
        prompt: Option<String>,
        steps: Vec<Line>,
        summary: String,
        #[serde(default)]
        outcome: SubagentOutcome,
    },
    BackgroundStart {
        id: String,
        kind: String,
        description: String,
    },
    BackgroundProgress {
        id: String,
        usage: Option<TaskUsage>,
        last_tool: Option<String>,
        summary: Option<String>,
    },
    BackgroundEnd {
        id: String,
        outcome: BackgroundOutcome,
        summary: String,
    },
    Goal {
        goal: Option<Goal>,
    },
    Pause {
        ms: u64,
    },
    RateLimit {
        resets_in_s: Option<u64>,
    },
    Failure {
        #[serde(with = "Kind")]
        kind: FailureKind,
        text: Option<String>,
        http_status: Option<u16>,
    },
    Retry {
        attempt: Option<u32>,
        max_attempts: Option<u32>,
        delay_ms: Option<u64>,
        text: Option<String>,
        http_status: Option<u16>,
    },
    Compaction {
        phase: Compaction,
        text: Option<String>,
    },
    Warning {
        #[serde(with = "Source")]
        source: HarnessWarningSource,
        name: Option<String>,
        text: String,
    },
    Connector {
        name: String,
        status: String,
        error: String,
    },
    RateWindow {
        status: String,
        window: String,
        resets_in_s: u64,
    },
    Crash {
        code: i32,
        stderr: String,
    },
    End,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Output {
    Text(String),
    Lines(Lines),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lines {
    lines: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Permission {
    wait_ms: u64,
    on_timeout: OnTimeout,
}

/// The only `version` there is.
const VERSION: u32 = 1;

impl Script {
    /// Reads the script `text` of the file at `file`, whose stem names it.
    ///
    /// # Errors
    ///
    /// A [`ScriptError`] naming the first line that doesn't read, or line 0
    /// for a file without a step.
    pub fn parse(file: &Path, text: &str) -> Result<Self, ScriptError> {
        let fail = |line: usize, reason: &dyn fmt::Display| ScriptError {
            file: file.to_path_buf(),
            line,
            reason: reason.to_string(),
        };
        let name = file
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or_else(|| fail(0, &"the file has no name"))?
            .to_owned();
        let mut script = Self {
            name,
            tokens_per_delta: (1, 1),
            start_failure: None,
            resume_failure: None,
            control_failure: None,
            unavailable_commands: Vec::new(),
            turns: Vec::new(),
        };
        let mut turn = Vec::new();
        let lines = text
            .lines()
            .enumerate()
            .map(|(index, raw)| (index + 1, raw.trim()))
            .filter(|(_, raw)| !raw.is_empty() && !raw.starts_with("//"));
        for (position, (number, raw)) in lines.enumerate() {
            let line: Line = serde_json::from_str(raw).map_err(|error| fail(number, &error))?;
            script
                .read(line, position == 0, &mut turn)
                .map_err(|reason| fail(number, &reason))?;
        }
        if !turn.is_empty() {
            script.turns.push(turn);
        }
        if script.turns.is_empty() {
            return Err(fail(0, &"the script has no steps"));
        }
        Ok(script)
    }

    /// Takes one line: the header if it is the `first`, the end of `turn`,
    /// or one more step of it.
    fn read(&mut self, line: Line, first: bool, turn: &mut Vec<Step>) -> Result<(), String> {
        match line {
            Line::Script {
                name,
                version,
                tokens_per_delta,
                start_failure,
                resume_failure,
                control_failure,
                unavailable_commands,
            } if first => {
                self.header(&name, version, tokens_per_delta)?;
                self.start_failure = start_failure;
                self.resume_failure = resume_failure;
                self.control_failure = control_failure;
                self.unavailable_commands = unavailable_commands;
                Ok(())
            }
            Line::Script { .. } => Err("`script` must be the first step".to_owned()),
            Line::End if turn.is_empty() => Err("a turn needs at least one step".to_owned()),
            Line::End => {
                self.turns.push(std::mem::take(turn));
                Ok(())
            }
            line => {
                turn.push(step(line, false)?);
                Ok(())
            }
        }
    }

    /// Takes the `script` line.
    fn header(
        &mut self,
        name: &str,
        version: u32,
        tokens_per_delta: Option<[u32; 2]>,
    ) -> Result<(), String> {
        if name != self.name {
            return Err(format!(
                "the script is named {name:?}, its file {:?}",
                self.name
            ));
        }
        if version != VERSION {
            return Err(format!("version {version} isn't {VERSION}"));
        }
        match tokens_per_delta {
            Some([least, most]) if least == 0 || least > most => {
                Err("tokens_per_delta must be [min, max] with 0 < min <= max".to_owned())
            }
            Some([least, most]) => {
                self.tokens_per_delta = (least, most);
                Ok(())
            }
            None => Ok(()),
        }
    }
}

/// Converts a script line to a step, or rejects it if it is invalid or
/// unavailable inside a Subagent when `inner` is set.
fn step(line: Line, inner: bool) -> Result<Step, String> {
    let step = match line {
        Line::Thinking { tokens, literal } => Step::Thinking(words(tokens, literal)?),
        Line::Text { tokens, literal } => Step::Text(words(tokens, literal)?),
        Line::Tool {
            name,
            input,
            result,
            took_ms,
            is_error,
            permission,
        } => Step::Tool(Tool {
            name,
            input,
            result: match result {
                Output::Text(text) => ToolOutput::Text(text),
                Output::Lines(Lines { lines }) => ToolOutput::Lines(lines),
            },
            took: took_ms.map(Duration::from_millis),
            is_error,
            permission: permission.map(|permission| PermissionWait {
                wait: Duration::from_millis(permission.wait_ms),
                on_timeout: permission.on_timeout,
            }),
        }),
        _ if inner => return Err("a Subagent's steps are text, thinking and tool only".to_owned()),
        Line::Tasks { todos } => Step::Tasks(todos),
        Line::Subagent {
            description,
            prompt,
            steps,
            summary,
            outcome,
        } => Step::Subagent(Subagent {
            description,
            prompt,
            steps: steps
                .into_iter()
                .map(|line| step(line, true))
                .collect::<Result<_, _>>()?,
            summary,
            outcome,
        }),
        Line::Pause { ms } => Step::Pause(Duration::from_millis(ms)),
        Line::SkillCommand { skill, command } => Step::SkillCommand { skill, command },
        Line::RateLimit { resets_in_s } => Step::RateLimit {
            resets_in: resets_in_s.map(Duration::from_secs),
        },
        Line::Crash { code, stderr } => Step::Crash { code, stderr },
        Line::Script { .. } | Line::End => {
            return Err("`script` and `end` can't be a Subagent's steps".to_owned());
        }
        line => return activity_step(line),
    };
    Ok(step)
}

/// Converts an activity `line` into its script step.
///
/// # Errors
///
/// What is wrong with a line that isn't a valid step.
fn activity_step(line: Line) -> Result<Step, String> {
    Ok(match line {
        Line::BackgroundStart {
            id,
            kind,
            description,
        } => Step::Background(Background::Started(BackgroundStarted {
            id,
            run_id: None,
            call: None,
            kind,
            description,
            is_backgrounded: Some(true),
            extra: Map::new(),
        })),
        Line::BackgroundProgress {
            id,
            usage,
            last_tool,
            summary,
        } => Step::Background(Background::Progress {
            id,
            run_id: None,
            usage,
            last_tool,
            summary,
        }),
        Line::BackgroundEnd {
            id,
            outcome,
            summary,
        } => Step::Background(Background::Ended(BackgroundEnded {
            id,
            run_id: None,
            call: None,
            outcome,
            summary,
            exit_code: None,
            duration_ms: None,
            output: None,
            extra: Map::new(),
        })),
        Line::Goal { goal } => Step::Goal(goal),
        line => return driver_step(line),
    })
}

/// Converts a Harness report line into the step that plays it.
fn driver_step(line: Line) -> Result<Step, String> {
    Ok(match line {
        Line::Failure {
            kind,
            text,
            http_status,
        } => Step::Driver(Box::new(Event::Failure(HarnessFailure {
            kind,
            text,
            http_status,
        }))),
        Line::Retry {
            attempt,
            max_attempts,
            delay_ms,
            text,
            http_status,
        } => Step::Driver(Box::new(Event::Retry(Retry {
            attempt,
            max_attempts,
            delay_ms,
            text,
            http_status,
        }))),
        Line::Compaction { phase, text } => Step::Driver(Box::new(phase.event(text))),
        Line::Warning { source, name, text } => {
            Step::Driver(Box::new(Event::Warning(HarnessWarning {
                source,
                name,
                text,
            })))
        }
        Line::Connector {
            name,
            status,
            error,
        } => Step::Connector(McpServer {
            name,
            status,
            extra: Map::from_iter([("error".into(), Value::String(error))]),
        }),
        Line::RateWindow {
            status,
            window,
            resets_in_s,
        } => Step::RateWindow {
            status,
            window,
            resets_in_s,
        },
        _ => return Err("expected a driver step".to_owned()),
    })
}

fn words(tokens: Option<u32>, literal: Option<String>) -> Result<Words, String> {
    match (tokens, literal) {
        (Some(tokens), None) if tokens > 0 => Ok(Words::Tokens(tokens)),
        (None, Some(literal)) if !literal.is_empty() => Ok(Words::Literal(literal)),
        _ => Err("give `tokens` above 0 or a non-empty `literal`, not both".to_owned()),
    }
}

/// Reads every `*.jsonl` script in `dir`, by name.
///
/// # Errors
///
/// A [`ScriptError`] for the first file that doesn't read, or for the
/// directory itself (line 0) when it can't be listed or holds no script.
pub fn load_dir(dir: &Path) -> Result<BTreeMap<String, Script>, ScriptError> {
    let fail = |file: &Path, reason: &dyn fmt::Display| ScriptError {
        file: file.to_path_buf(),
        line: 0,
        reason: reason.to_string(),
    };
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|error| fail(dir, &error))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "jsonl")
        })
        .collect();
    files.sort();
    let mut scripts = BTreeMap::new();
    for file in files {
        let text = std::fs::read_to_string(&file).map_err(|error| fail(&file, &error))?;
        let script = Script::parse(&file, &text)?;
        scripts.insert(script.name.clone(), script);
    }
    if scripts.is_empty() {
        return Err(fail(dir, &"holds no *.jsonl script"));
    }
    Ok(scripts)
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use serde_json::json;

    use super::{OnTimeout, PermissionWait, Script, Step, Tool, ToolOutput, Words, load_dir};

    /// Parses the script `text` at a fixed test path.
    fn parse(text: &str) -> Result<Script, super::ScriptError> {
        Script::parse(Path::new("dir/mix.jsonl"), text)
    }

    /// A malformed Harness step reports its own line without accepting extra fields.
    #[test]
    fn new_driver_steps_validate_their_fields() {
        for text in [
            r#"{"step":"failure","kind":"missing"}"#,
            r#"{"step":"failure","kind":"rate_limit","http_status":65536}"#,
            r#"{"step":"retry","delay_ms":-1}"#,
            r#"{"step":"compaction","phase":"unrecognized"}"#,
            r#"{"step":"warning","source":"config","text":"warning","extra":"field"}"#,
        ] {
            assert_eq!(parse(text).unwrap_err().line, 1, "{text}");
        }
    }

    #[test]
    fn turns_end_at_end_and_at_the_end_of_the_file() {
        let script = parse(
            "{\"step\":\"script\",\"name\":\"mix\",\"version\":1,\"tokens_per_delta\":[1,4]}\n\
             // a comment\n\
             \n\
             {\"step\":\"text\",\"tokens\":3}\n\
             {\"step\":\"end\"}\n\
             {\"step\":\"tool\",\"name\":\"Bash\",\"input\":{\"command\":\"cargo test\"},\
              \"result\":{\"lines\":2},\"permission\":{\"wait_ms\":3000,\"on_timeout\":\"deny\"}}\n",
        )
        .unwrap();

        assert_eq!(script.name, "mix");
        assert_eq!(script.tokens_per_delta, (1, 4));
        assert_eq!(script.turns.len(), 2);
        assert_eq!(script.turns[0], [Step::Text(Words::Tokens(3))]);
        assert_eq!(
            script.turns[1],
            [Step::Tool(Tool {
                name: "Bash".to_owned(),
                input: json!({"command": "cargo test"}),
                result: ToolOutput::Lines(2),
                took: None,
                is_error: false,
                permission: Some(PermissionWait {
                    wait: Duration::from_secs(3),
                    on_timeout: OnTimeout::Deny,
                }),
            })]
        );
    }

    #[test]
    fn a_bad_line_is_named_by_file_and_line() {
        for (text, line) in [
            (
                "{\"step\":\"text\",\"tokens\":3}\n{\"step\":\"text\",\"words\":3}",
                2,
            ),
            ("{\"step\":\"text\",\"tokens\":3,\"literal\":\"hi\"}", 1),
            ("{\"step\":\"text\"}", 1),
            ("{\"step\":\"end\"}", 1),
            (
                "{\"step\":\"text\",\"tokens\":1}\n{\"step\":\"script\",\"name\":\"x\",\"version\":1}",
                2,
            ),
            (
                "{\"step\":\"subagent\",\"description\":\"d\",\"steps\":[{\"step\":\"pause\",\"ms\":1}],\"summary\":\"s\"}",
                1,
            ),
            ("", 0),
        ] {
            let error = parse(text).unwrap_err();
            assert_eq!(
                (error.file.as_path(), error.line),
                (Path::new("dir/mix.jsonl"), line),
                "{text}"
            );
        }
    }

    #[test]
    fn a_directory_without_scripts_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load_dir(dir.path()).unwrap_err().line, 0);

        std::fs::write(
            dir.path().join("e2e.jsonl"),
            "{\"step\":\"text\",\"literal\":\"ok\"}",
        )
        .unwrap();
        std::fs::write(dir.path().join("notes.txt"), "not a script").unwrap();
        let scripts = load_dir(dir.path()).unwrap();
        assert_eq!(scripts.keys().collect::<Vec<_>>(), ["e2e"]);
    }
}
