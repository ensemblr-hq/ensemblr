//! `RenderDocuments`: threads and diffs as Markdown documents a chat's
//! Attachments store (phase 8). A thread is its whole conversation
//! (`thread_document`, `github_thread_document`); Add all to chat takes the
//! unresolved ones, Ensemblr's then GitHub's, at most ten, and says how
//! many there were when it capped; a diff is Builder A's patch text at the
//! agents' budget.

use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_core::review::comment::{ADD_ALL_CAP, Document, thread_document};
use ensemblr_core::review::patch::AGENT_BUDGET;
use ensemblr_core::review::pr::github_thread_document;
use ensemblr_protocol::{DocumentSelection, Failure, ReviewFailure};

use super::positions;
use crate::review::{changes, forge};
use crate::shared::Shared;

/// The documents `selection` makes, and how many there were when more
/// than the cap.
pub(super) async fn render(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    selection: DocumentSelection,
) -> Result<(Vec<Document>, Option<u32>), Failure> {
    super::known(shared, workspace)?;
    positions::load(shared, workspace).await;
    match selection {
        DocumentSelection::Comments { comments } => {
            let mut documents = Vec::with_capacity(comments.len());
            for id in comments {
                let comment = shared
                    .review
                    .records
                    .read(workspace, |state| state.comments.get(&id).cloned())
                    .ok_or(Failure::Review(ReviewFailure::UnknownComment {
                        comment: id,
                    }))?;
                let placement = positions::placement(shared, workspace, &comment);
                documents.push(thread_document(&comment, placement));
            }
            Ok((documents, None))
        }
        DocumentSelection::Github { urls } => {
            let threads = forge::threads(shared, workspace).await.threads;
            let documents = urls
                .iter()
                .filter_map(|url| {
                    threads.iter().find(|thread| {
                        thread
                            .comments
                            .first()
                            .is_some_and(|first| first.url == *url)
                    })
                })
                .map(github_thread_document)
                .collect();
            Ok((documents, None))
        }
        DocumentSelection::AllUnresolved => Ok(unresolved(shared, workspace).await),
        DocumentSelection::Diff { source, path } => {
            let patch = changes::file_patch(shared, workspace, source, &path, AGENT_BUDGET).await?;
            let mut markdown = format!("# Diff of `{path}`\n\n{}", fenced_diff(&patch.text));
            if patch.cut {
                markdown.push_str(
                    "\nThe diff was cut at a hunk boundary to fit; read the file for the rest.\n",
                );
            }
            let document = Document {
                file_name: format!("diff-{}.md", path.file_name()),
                markdown,
            };
            Ok((vec![document], None))
        }
    }
}

/// Every unresolved thread, Ensemblr's oldest first then GitHub's, at most
/// [`ADD_ALL_CAP`].
async fn unresolved(shared: &Shared, workspace: WorkspaceId) -> (Vec<Document>, Option<u32>) {
    let ours: Vec<Document> = shared.review.records.read(workspace, |state| {
        state
            .comments
            .values()
            .filter(|comment| comment.resolved.is_none())
            .map(|comment| {
                thread_document(comment, positions::placement(shared, workspace, comment))
            })
            .collect()
    });
    let theirs = forge::threads(shared, workspace)
        .await
        .threads
        .into_iter()
        .filter(|thread| !thread.resolved)
        .map(|thread| github_thread_document(&thread));
    let mut documents: Vec<Document> = ours.into_iter().chain(theirs).collect();
    let total = documents.len();
    documents.truncate(ADD_ALL_CAP);
    let capped = (total > ADD_ALL_CAP).then(|| u32::try_from(total).unwrap_or(u32::MAX));
    (documents, capped)
}

/// `patch` in a `diff` block, its fence longer than any run of backticks
/// in it.
fn fenced_diff(patch: &str) -> String {
    let longest = patch
        .split(|character| character != '`')
        .map(str::len)
        .max()
        .unwrap_or(0);
    let fence = "`".repeat(longest.max(2) + 1);
    format!("{fence}diff\n{}\n{fence}\n", patch.trim_end_matches('\n'))
}

#[cfg(test)]
mod tests {
    use super::fenced_diff;

    #[test]
    fn a_diff_is_fenced_past_its_own_backticks() {
        assert_eq!(fenced_diff("+a\n"), "```diff\n+a\n```\n");
        assert_eq!(fenced_diff("+```\n"), "````diff\n+```\n````\n");
    }
}
