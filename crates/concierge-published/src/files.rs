//! A copy's files: how a turn's Outputs show on the page, the list the
//! reader page opens them by, and what the page previews of each.

use std::{collections::HashSet, fmt::Write};

use concierge_sync::wire::{PublishedEntry, PublishedEntryKind, PublishedFile};

use super::{CopyPage, Preview, escape};

/// How many bytes of a text file its preview reads.
const PREVIEW_BYTES: usize = 4096;
/// How many lines of it the preview shows.
const PREVIEW_LINES: usize = 6;

/// The type the reader page gives a file, by its extension. Only pictures
/// and plain text open in the browser; the rest download.
#[must_use]
pub fn media_type(path: &str) -> &'static str {
    let name = path.rsplit('/').next().unwrap_or(path);
    let Some((_, extension)) = name.rsplit_once('.') else {
        return "application/octet-stream";
    };
    match extension.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "md" | "markdown" | "txt" | "csv" | "tsv" | "json" | "jsonl" | "yaml" | "yml" | "toml"
        | "xml" | "html" | "htm" | "css" | "js" | "mjs" | "ts" | "tsx" | "jsx" | "rs" | "py"
        | "sh" | "log" | "sql" | "ini" | "cfg" | "conf" | "c" | "h" | "cpp" | "go" | "java"
        | "rb" | "php" | "swift" | "kt" | "lua" | "tex" | "rst" | "diff" | "patch" => "text/plain",
        _ => "application/octet-stream",
    }
}

/// What the page shows of the file at `path` that holds `bytes`: a picture,
/// the first lines of a text that is UTF-8, or a download.
#[must_use]
pub fn preview(path: &str, bytes: &[u8]) -> Preview {
    match media_type(path) {
        "text/plain" => text_preview(bytes).unwrap_or(Preview::Other),
        "application/octet-stream" => Preview::Other,
        _ => Preview::Picture,
    }
}

/// The first lines of `bytes`, if they are UTF-8.
fn text_preview(bytes: &[u8]) -> Option<Preview> {
    let head = bytes.get(..PREVIEW_BYTES).unwrap_or(bytes);
    let text = match std::str::from_utf8(head) {
        Ok(text) => text,
        // A character cut in half by the limit is not a reason to give up.
        Err(error) if head.len() < bytes.len() && error.error_len().is_none() => {
            std::str::from_utf8(head.get(..error.valid_up_to())?).ok()?
        }
        Err(_) => return None,
    };
    let lines: Vec<&str> = text.lines().take(PREVIEW_LINES).collect();
    Some(Preview::Text(lines.join("\n")))
}

/// The files the reader page can fetch: those with bytes, by number.
pub(super) fn manifest(page: &CopyPage<'_>) -> Vec<serde_json::Value> {
    page.copy
        .files
        .iter()
        .enumerate()
        .filter(|(index, file)| file.blob.is_some() && shown(page, *index))
        .map(|(number, file)| {
            serde_json::json!({
                "number": number,
                "name": name(file),
                "type": media_type(&file.path),
                "size": file.size,
            })
        })
        .collect()
}

/// Whether the page has the bytes of file `index`.
fn shown(page: &CopyPage<'_>, index: usize) -> bool {
    !matches!(page.previews.get(index), None | Some(Preview::Missing))
}

/// The file's name, without the folders it is in.
fn name(file: &PublishedFile) -> &str {
    file.path.rsplit('/').next().unwrap_or(&file.path)
}

/// The Outputs of a turn, together at its end.
pub(super) fn render(page: &CopyPage<'_>, entries: &[PublishedEntry], html: &mut String) {
    let mut files = Vec::new();
    let mut seen = HashSet::new();
    let mut created_files = HashSet::new();
    for entry in entries {
        if let PublishedEntryKind::Output { file, created } = entry.kind {
            let Ok(index) = usize::try_from(file) else {
                continue;
            };
            if seen.insert(index) {
                files.push(index);
            }
            if created {
                created_files.insert(index);
            }
        }
    }
    if files.is_empty() {
        return;
    }
    html.push_str("<section class=outputs><h3>Outputs</h3>");
    for index in files {
        let Some(file) = page.copy.files.get(index) else {
            continue;
        };
        let preview = if file.blob.is_some() {
            page.previews.get(index).unwrap_or(&Preview::Missing)
        } else {
            &Preview::Missing
        };
        let path = escape(&file.path);
        let meta = meta(file, created_files.contains(&index));
        let n = index;
        match preview {
            Preview::Picture => {
                let _ = write!(
                    html,
                    "<article class=file><a data-file={n}><img data-file={n} alt=\"{path}\"></a><a data-file={n}><strong>{path}</strong></a><small>{meta}</small><a data-file={n} data-download>Download</a></article>"
                );
            }
            Preview::Text(lines) => {
                let _ = write!(
                    html,
                    "<article class=file><a data-file={n}><strong>{path}</strong></a><small>{meta}</small><pre class=lines>{}</pre><a data-file={n} data-download>Download</a></article>",
                    escape(lines)
                );
            }
            Preview::Other => {
                let _ = write!(
                    html,
                    "<article class=file><a data-file={n} data-download><strong>{path}</strong></a><small>{meta}</small><a data-file={n} data-download>Download</a></article>"
                );
            }
            Preview::Missing => {
                let _ = write!(
                    html,
                    "<article class=file><strong>{path}</strong><small>{meta}</small><small class=missing>The copy doesn't include this file.</small></article>"
                );
            }
        }
    }
    html.push_str("</section>");
}

/// What a file's card says under its name: its kind, its size, and whether
/// the Task made it.
fn meta(file: &PublishedFile, created: bool) -> String {
    let kind = name(file)
        .rsplit_once('.')
        .map(|(_, ext)| ext)
        .filter(|ext| !ext.is_empty())
        .unwrap_or("file")
        .to_ascii_uppercase();
    format!(
        "{} · {}{}",
        escape(&kind),
        size(file.size),
        if created { " · created" } else { "" }
    )
}

fn size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    if bytes < 1024 * 1024 {
        return format!("{} KB", bytes.div_ceil(1024));
    }
    format!("{} MB", bytes.div_ceil(1024 * 1024))
}
