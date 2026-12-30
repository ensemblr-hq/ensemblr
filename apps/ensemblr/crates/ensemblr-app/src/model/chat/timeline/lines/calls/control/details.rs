//! The facts shown after the action on an Ensemblr call line.

use ensemblr_ui::timeline::ChatTab;
use serde_json::Value;

use super::{field, tab, unanswered_questionnaire};
use crate::strings::control_calls::{self as words, Op};
use crate::strings::memory as memory_words;

/// The operation and the input and result objects it may name.
#[derive(Clone, Copy)]
pub(super) struct Facts<'a> {
    pub(super) op: Op,
    pub(super) input: &'a Value,
    pub(super) result: &'a Value,
}

impl<'a> Facts<'a> {
    /// Whether the input explicitly enabled the flag at `path`.
    pub(super) fn asked(self, path: &str) -> bool {
        self.input.pointer(path).and_then(Value::as_bool) == Some(true)
    }

    /// Whether the result explicitly set the flag at `path` to true.
    pub(super) fn replied_yes(self, path: &str) -> bool {
        self.result.pointer(path).and_then(Value::as_bool) == Some(true)
    }

    /// Whether the result explicitly set the flag at `path` to false.
    pub(super) fn replied_no(self, path: &str) -> bool {
        self.result.pointer(path).and_then(Value::as_bool) == Some(false)
    }

    /// Returns the returned text at `path`, falling back to the supplied text.
    fn text(self, path: &str) -> Option<&'a str> {
        field(self.result, path).or_else(|| field(self.input, path))
    }

    /// Returns the total number of agents in a wait when the wire names the set.
    pub(super) fn agent_count(self) -> Option<usize> {
        match self.wait_counts() {
            (Some(done), Some(pending)) => done.checked_add(pending),
            _ => len(self.input, "/targets"),
        }
        .filter(|count| *count > 0)
    }

    /// Reads both wait counts from the compact summary or the complete legacy arrays.
    fn wait_counts(self) -> (Option<usize>, Option<usize>) {
        let count = |path| usize::try_from(self.result.pointer(path)?.as_u64()?).ok();
        (
            count("/agentSummary/settled").or_else(|| len(self.result, "/completed")),
            count("/agentSummary/pending").or_else(|| len(self.result, "/pending")),
        )
    }

    /// Returns the result of a queued command when it names the job's state.
    pub(super) fn job_verb(self) -> Option<&'static str> {
        match field(self.result, "/jobs/0/state")? {
            "queued" => Some(words::JOB_QUEUED.get()),
            "running" => Some(words::JOB_RUNNING.get()),
            "exited" => match self.result.pointer("/jobs/0/exitCode")?.as_i64()? {
                0 => Some(words::JOB_FINISHED.get()),
                _ => Some(words::JOB_FAILED.get()),
            },
            _ => None,
        }
    }

    /// Returns a single chat tab and the rest of the line's description.
    pub(super) fn target(self) -> (Option<ChatTab>, Option<String>) {
        use Op as O;
        let title = self.title();
        let tab = self.session_id().map(|id| tab(id, title));
        let extra = match self.op {
            O::SpawnChatTab | O::StartConversation => self.launch_model().map(str::to_owned),
            O::SendFollowUp => field(self.input, "/prompt").map(excerpt),
            O::WaitForAgents => {
                let (settled, pending) = self.wait_counts();
                words::settled(settled, pending)
            }
            O::GetConversationStatus => field(self.result, "/status").map(humanize),
            O::ReadConversation => count(self.result, "/entries", words::entries),
            O::CloseTab | O::FocusTab | O::GetLastMessage | O::StartReview => None,
            _ => self.other_target(),
        };
        let target = if tab.is_none() {
            join(title, extra.as_deref())
        } else {
            extra
        };
        (tab, target)
    }

    /// Returns the title the tool really named, including a wait's single result.
    fn title(self) -> Option<&'a str> {
        use Op as O;
        match self.op {
            O::SpawnChatTab
            | O::StartConversation
            | O::StartReview
            | O::SetName
            | O::SetSummary
            | O::ExitPlanMode => self.text("/title"),
            O::WaitForAgents if self.agent_count() == Some(1) => {
                field(self.result, "/completed/0/title")
                    .or_else(|| field(self.result, "/pending/0/title"))
                    .or_else(|| field(self.result, "/agentSummary/title"))
            }
            O::FocusTab => field(self.result, "/title"),
            _ => None,
        }
    }

    /// Returns the one chat tab deliberately targeted by the operation.
    fn session_id(self) -> Option<&'a str> {
        use Op as O;
        match self.op {
            O::WaitForAgents if self.agent_count() == Some(1) => {
                field(self.result, "/agentSummary/agentSessionId")
                    .or_else(|| field(self.result, "/completed/0/agentSessionId"))
                    .or_else(|| field(self.result, "/pending/0/agentSessionId"))
                    .or_else(|| field(self.input, "/targets/0"))
            }
            O::SpawnChatTab | O::StartConversation | O::StartReview | O::FocusTab | O::CloseTab => {
                self.text("/chatTabId")
            }
            O::SendFollowUp
            | O::GetConversationStatus
            | O::GetLastMessage
            | O::ReadConversation => self.text("/agentSessionId"),
            _ => None,
        }
    }

    /// Returns the named model's display name when present, otherwise the supplied model name.
    fn launch_model(self) -> Option<&'a str> {
        field(self.result, "/model/displayName")
            .or_else(|| field(self.result, "/displayName"))
            .or_else(|| field(self.input, "/model"))
    }

    /// Returns the description of a call that does not show a chat tab.
    fn other_target(self) -> Option<String> {
        use Op as O;
        match self.op {
            O::NotifyOrchestrator | O::MessageConcierge => {
                field(self.input, "/message").map(excerpt)
            }
            O::StartTerminal
            | O::StopTerminal
            | O::FocusDockTab
            | O::ReadTerminalOutput
            | O::WriteTerminal => self.terminal(),
            O::RunQueued | O::WaitForJob | O::CancelJob => self.job(),
            O::OpenTab => self.preview(),
            O::FocusPanel => field(self.input, "/panel").map(humanize),
            O::FocusWorkspace
            | O::CreateWorkspace
            | O::GetWorkspaceStatus
            | O::SetWorkspaceStatus
            | O::MergePullRequest => self.workspace(),
            O::SetBranchName => field(self.result, "/branchName")
                .or_else(|| self.text("/name"))
                .map(str::to_owned),
            O::GetWorkspaceDiff
            | O::GetDiffComments
            | O::AddDiffComments
            | O::ResolveDiffComments => self.diff(),
            O::GetLinkedIssue => field(self.result, "/issue/identifier").map(str::to_owned),
            O::LinearGetIssue
            | O::KaneoGetIssue
            | O::LinearCreateComment
            | O::KaneoCreateComment
            | O::LinearCreateIssue
            | O::KaneoCreateIssue
            | O::LinearUpdateIssue
            | O::KaneoUpdateIssue => self.issue(),
            O::LinearListIssues | O::KaneoListIssues => join(
                field(self.input, "/query"),
                count(self.result, "/issues", words::issues).as_deref(),
            ),
            O::SaveMemory | O::DeleteMemory | O::RecallMemory => self.memory_target(),
            O::GetAppSettings | O::UpdateAppSettings => self.settings(),
            O::AskUserQuestion if unanswered_questionnaire(self.result) => {
                field(self.result, "/summary").map(str::to_owned)
            }
            O::AskUserQuestion => count(self.input, "/questions", words::questions),
            O::ExitPlanMode => field(self.result, "/planPath").map(str::to_owned),
            _ => self.list_count(),
        }
    }

    /// Returns what a memory call wrote, deleted or asked for.
    fn memory_target(self) -> Option<String> {
        match self.op {
            Op::SaveMemory => self.memory(field(self.input, "/description")),
            Op::DeleteMemory => self.memory(field(self.result, "/description")),
            _ => join(
                field(self.input, "/query")
                    .map(str::to_owned)
                    .or_else(|| self.recalled())
                    .as_deref(),
                count(self.result, "/memories", words::memories).as_deref(),
            ),
        }
    }

    /// Returns the names a recall asked for, on one line.
    fn recalled(self) -> Option<String> {
        let names = self.input.pointer("/names")?.as_array()?;
        let names: Vec<&str> = names.iter().filter_map(Value::as_str).collect();
        (!names.is_empty()).then(|| names.join(", "))
    }

    /// Returns the total returned by a list operation, if the result contains it.
    fn list_count(self) -> Option<String> {
        [
            (Op::ListModels, "/models", words::models as words::Noun),
            (Op::ListRunScripts, "/scripts", words::scripts),
            (Op::ListTerminals, "/terminals", words::terminals),
            (Op::ListProjects, "/projects", words::projects),
            (Op::ListWorkspaces, "/workspaces", words::workspaces),
            (Op::ListWorktrees, "/worktrees", words::worktrees),
            (Op::ListTabs, "/tabs", words::tabs),
            (Op::LinearGetMetadata, "/teams", words::teams),
            (Op::KaneoGetMetadata, "/teams", words::teams),
        ]
        .into_iter()
        .find(|(op, _, _)| *op == self.op)
        .and_then(|(_, path, labels)| count(self.result, path, labels))
    }

    /// Returns the terminal kind or name, and a preview of what was written if available.
    fn terminal(self) -> Option<String> {
        let kind = match field(self.input, "/kind") {
            Some("setup") => Some(words::SETUP_SCRIPT.get()),
            Some("run") => Some(words::RUN_SCRIPT.get()),
            Some("spawn") => Some(words::SHELL.get()),
            _ => None,
        };
        let name = self
            .text("/scriptName")
            .or(kind)
            .or_else(|| field(self.result, "/command"));
        let input = field(self.input, "/input").map(excerpt);
        join(name, input.as_deref())
    }

    /// Returns the queue label, command or named job, plus the process outcome when given.
    fn job(self) -> Option<String> {
        let label = field(self.result, "/jobs/0/label")
            .filter(|_| len(self.result, "/jobs") == Some(1))
            .or_else(|| field(self.result, "/job/label"))
            .or_else(|| field(self.input, "/label"))
            .or_else(|| field(self.input, "/command"))
            .or_else(|| self.text("/jobId"));
        let summary = match self
            .result
            .pointer("/jobs/0/exitCode")
            .and_then(Value::as_i64)
        {
            Some(code) if self.op == Op::RunQueued && code != 0 => Some(words::exit_code(code)),
            _ if label.is_none() => count(self.result, "/jobs", words::jobs)
                .or_else(|| count(self.input, "/jobIds", words::jobs)),
            _ => None,
        };
        join(label, summary.as_deref())
    }

    /// Returns the file or review comment a preview opened.
    fn preview(self) -> Option<String> {
        let variant = field(self.input, "/variant").map(humanize);
        let subject = field(self.input, "/filePath")
            .or_else(|| field(self.input, "/commentBody"))
            .map(excerpt)
            .or_else(|| {
                self.input
                    .pointer("/prNumber")?
                    .as_u64()
                    .map(words::pull_request)
            });
        join(variant.as_deref(), subject.as_deref())
    }

    /// Returns a Workspace's name and status or a pull request's number and merge method.
    fn workspace(self) -> Option<String> {
        if self.op == Op::MergePullRequest {
            let number = self
                .result
                .pointer("/prNumber")
                .and_then(Value::as_u64)
                .map(words::pull_request);
            let method = field(self.input, "/method").map(humanize);
            return join(number.as_deref(), method.as_deref());
        }
        let status = self.text("/status").map(humanize);
        join(self.text("/name"), status.as_deref())
    }

    /// Returns the changed path and a count of files or comments when known.
    fn diff(self) -> Option<String> {
        use Op as O;
        let count = match self.op {
            O::GetWorkspaceDiff => self
                .result
                .pointer("/summary/files")
                .and_then(Value::as_u64)
                .and_then(|n| usize::try_from(n).ok())
                .map(words::files),
            O::AddDiffComments => count(self.result, "/commentIds", words::comments)
                .or_else(|| count(self.input, "/comments", words::comments)),
            O::ResolveDiffComments => count(self.result, "/resolvedIds", words::comments)
                .or_else(|| count(self.input, "/commentIds", words::comments)),
            _ => count(self.result, "/comments", words::comments),
        };
        let path = field(self.input, "/filePath").or_else(|| {
            field(self.input, "/comments/0/filePath")
                .filter(|_| len(self.input, "/comments") == Some(1))
        });
        join(path, count.as_deref())
    }

    /// Returns the issue's identifier and title, or a comment excerpt when the title is absent.
    fn issue(self) -> Option<String> {
        let identifier = field(self.result, "/issue/identifier")
            .or_else(|| field(self.result, "/identifier"))
            .or_else(|| {
                field(self.result, "/message")?
                    .strip_prefix("Commented on ")?
                    .strip_suffix('.')
            })
            .or_else(|| field(self.input, "/issueId"));
        let title = field(self.result, "/issue/title")
            .or_else(|| field(self.input, "/title"))
            .or_else(|| field(self.input, "/commentBody"));
        join(identifier, title)
    }

    /// Returns where a memory call wrote, from the place its input names, and
    /// what about: its `summary`, when it has one.
    fn memory(self, summary: Option<&str>) -> Option<String> {
        let place = field(self.input, "/place").map(|place| match place {
            "all" => memory_words::ALL.get(),
            _ => memory_words::THIS_REPOSITORY.get(),
        });
        join(place, summary)
    }

    /// Returns the settings groups the input changed, without their values.
    fn settings(self) -> Option<String> {
        let settings = if self.result.is_object() && self.op == Op::GetAppSettings {
            self.result
        } else {
            self.input
        };
        let names = words::SETTINGS_GROUPS
            .iter()
            .filter(|(key, _)| settings.get(key).is_some_and(Value::is_object))
            .map(|(_, label)| label.get())
            .collect::<Vec<_>>();
        (!names.is_empty()).then(|| names.join(", "))
    }
}

/// Returns the number of elements at `path` in the JSON `value` if it is an array.
fn len(value: &Value, path: &str) -> Option<usize> {
    value.pointer(path)?.as_array().map(Vec::len)
}

/// Formats the array length or explicit count at `path` using the given labels.
fn count(value: &Value, path: &str, labels: words::Noun) -> Option<String> {
    let count =
        len(value, path).or_else(|| usize::try_from(value.pointer(path)?.as_u64()?).ok())?;
    Some(labels(count))
}

/// Returns the nonempty parts as one short description, in reading order.
fn join(a: Option<&str>, b: Option<&str>) -> Option<String> {
    match (a, b) {
        (Some(a), Some(b)) => Some(format!("{} · {}", excerpt(a), excerpt(b))),
        (Some(value), None) | (None, Some(value)) => Some(excerpt(value)),
        (None, None) => None,
    }
}

/// Returns a single line of at most 96 characters from `text` at a word boundary.
fn excerpt(text: &str) -> String {
    const LIMIT: usize = 96;
    let first = text.lines().next().unwrap_or_default();
    let end = first.char_indices().nth(LIMIT).map(|(at, _)| at);
    if let Some(end) = end {
        let head = first.get(..end).unwrap_or_default();
        let head = head
            .rsplit_once(char::is_whitespace)
            .map_or(head, |(head, _)| head);
        format!("{}…", head.trim_end())
    } else if first.len() < text.len() {
        format!("{}…", first.trim_end())
    } else {
        first.to_owned()
    }
}

/// Turns a wire enum's separators into spaces for the description.
fn humanize(text: &str) -> String {
    text.replace(['-', '_'], " ")
}
